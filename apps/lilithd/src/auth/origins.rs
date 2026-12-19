//! HEARTH-01 "Add this address": a live owner with a fresh step-up adds an origin (a domain
//! after starting on localhost, say) and gets a one-time add-device link ON that origin; the
//! passkey made there binds to its rp id. Quick-tunnel names are refused (400
//! `ephemeral_origin`). The link redeems on the public `/admin/api/auth/link/*` routes,
//! which pick the relying party by `Origin`. Nothing is ever removed (no-wipe).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use lilith_auth::devices::qr::Qr;
use lilith_auth::rbac;
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use lilith_auth::session::Session;
use lilith_auth::webauthn::Error as WaError;
use serde::Deserialize;
use serde_json::json;

use crate::audit::ChainHook;
use crate::state::{err, internal, json, AppState};

/// Rows for `perms::table()`.
pub const ROUTES: &str = "\
GET /admin/api/origins session:live owner
POST /admin/api/origins session:live owner, CSRF, step-up";

pub fn routes() -> Router<AppState> {
    Router::new().route("/admin/api/origins", get(list).post(add))
}

/// `Some(403)` unless `s` belongs to a live owner (checked in the database, never a token).
fn not_owner(st: &AppState, s: &Session) -> Option<Response> {
    match rbac::in_tx(&st.store, |c| rbac::role_of(c, s.user)) {
        Ok(r) if r == "owner" => None,
        Ok(_) | Err(rbac::Error::UnknownUser(_)) => Some(err(StatusCode::FORBIDDEN, "owner_only")),
        Err(e) => Some(internal(e)),
    }
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Some(r) = not_owner(&st, &s) {
        return r;
    }
    match st.passkeys.origins(&st.store) {
        Ok(o) => json(StatusCode::OK, json!({ "primary": o[0], "origins": o })),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct Add {
    origin: String,
}

async fn add(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Json(b): Json<Add>,
) -> Response {
    if let Some(r) = not_owner(&st, &s) {
        return r;
    }
    let origin = match st
        .passkeys
        .add_origin(&st.store, &b.origin, &s.id.to_string())
    {
        Ok(o) => o,
        Err(WaError::BadOrigin) => return err(StatusCode::BAD_REQUEST, "bad_origin"),
        Err(WaError::EphemeralOrigin) => return err(StatusCode::BAD_REQUEST, "ephemeral_origin"),
        Err(e) => return internal(e),
    };
    let (who, data) = (
        s.user.to_string(),
        json!({ "by_session": s.id.to_string() }),
    );
    let logged = st
        .store
        .write(|c| crate::audit::append_on(c, &who, "origin.add", &origin, &data.to_string()));
    if let Err(e) = logged {
        return internal(e);
    }
    match st.devices.create_link(&st.store, &ChainHook, &s, s.user) {
        Ok(l) => {
            let url = format!("{origin}/admin/add-device#{}", l.token);
            let Ok(qr) = Qr::encode(url.as_bytes()) else {
                return internal("add link too long for a QR code");
            };
            let body = json!({ "origin": origin, "link": url, "svg": qr.svg(),
                "expires_ms": l.expires_ms });
            json(StatusCode::OK, body)
        }
        Err(e) => e.into_response(),
    }
}
