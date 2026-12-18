//! W1-29: the user's own devices (passkeys) under /admin/api/account over `Devices`. No key
//! material listed; writes need CSRF; remove, add and link need step-up (401 `StepUp`
//! hint). Sessions and recovery codes: [`crate::account_sessions`].

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use lilith_auth::devices::qr::Qr;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_auth::webauthn::RegisterPublicKeyCredential;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::audit::ChainHook;
use crate::state::{err, json, AppState};

pub fn routes() -> Router<AppState> {
    let d = "/admin/api/account/devices";
    Router::new()
        .route(d, get(list))
        .route(&format!("{d}/{{id}}"), put(label).delete(remove))
        .route(&format!("{d}/link"), post(link))
        .route(&format!("{d}/add/begin"), post(add_begin))
        .route(&format!("{d}/add/finish"), post(add_finish))
        .merge(crate::account_sessions::routes())
}

/// A device id from the path; `None` answers like the library's unknown device.
fn device(id: &str) -> Option<Ulid> {
    id.parse().ok()
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    match st.devices.list(&st.store, s.user, s.user) {
        Ok(v) => {
            let rows: Vec<_> = v
                .iter()
                .map(|d| json!({ "id": d.id.to_string(), "label": d.label, "created_at": d.created_at, "last_used_at": d.last_used_at, "established_by": d.established_by }))
                .collect();
            json(StatusCode::OK, json!({ "devices": rows }))
        }
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct Label {
    label: String,
}

async fn label(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Label>,
) -> Response {
    let Some(id) = device(&id) else {
        return err(StatusCode::NOT_FOUND, "unknown_device");
    };
    match st
        .devices
        .label(&st.store, &ChainHook, s.user, id, &b.label)
    {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => e.into_response(),
    }
}

async fn remove(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    let Some(id) = device(&id) else {
        return err(StatusCode::NOT_FOUND, "unknown_device");
    };
    match st.devices.remove(&st.store, &ChainHook, &s, id) {
        Ok(n) => json(StatusCode::OK, json!({ "ok": true, "sessions_ended": n })),
        Err(e) => e.into_response(),
    }
}

/// A single-use add link for this user, shown once: the link (token in the fragment,
/// origin from config, never from `Host`) and its QR as SVG. Nothing is stored but the hash.
async fn link(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    match st.devices.create_link(&st.store, &ChainHook, &s, s.user) {
        Ok(l) => {
            let url = format!("{}/admin/add-device#{}", st.origin, l.token);
            let Ok(qr) = Qr::encode(url.as_bytes()) else {
                return crate::state::internal("add link too long for a QR code");
            };
            let (id, svg, exp) = (l.id.to_string(), qr.svg(), l.expires_ms);
            let body = json!({ "id": id, "link": url, "svg": svg, "expires_ms": exp });
            json(StatusCode::OK, body)
        }
        Err(e) => e.into_response(),
    }
}

async fn add_begin(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    match st.devices.start_add(&st.store, &s) {
        Ok((id, options)) => json(
            StatusCode::OK,
            json!({ "ceremony": id.to_string(), "options": options }),
        ),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct AddFinish {
    ceremony: String,
    label: String,
    credential: RegisterPublicKeyCredential,
}

async fn add_finish(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<AddFinish>,
) -> Response {
    let Ok(ceremony) = b.ceremony.parse::<Ulid>() else {
        return err(StatusCode::BAD_REQUEST, "bad_challenge");
    };
    let r = st
        .devices
        .finish_add(&st.store, &ChainHook, &s, ceremony, &b.credential, &b.label);
    match r {
        Ok(id) => json(StatusCode::OK, json!({ "ok": true, "id": id.to_string() })),
        Err(e) => e.into_response(),
    }
}
