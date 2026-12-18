//! W1-29: the signed-in user's sessions (list, revoke) and a fresh recovery-code set,
//! under /admin/api/account. Sessions carry no token material; `current` marks the one
//! making the request. Recovery needs step-up and shows its codes exactly once.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_auth::session::Error as SessionError;
use lilith_store::Ulid;
use serde_json::json;

use crate::audit::ChainHook;
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/account/sessions", get(list))
        .route("/admin/api/account/sessions/{id}", delete(revoke))
        .route("/admin/api/account/recovery", post(recovery))
}

fn refused(e: SessionError) -> Response {
    match e {
        SessionError::UnknownSession(_) | SessionError::Unknown => {
            err(StatusCode::NOT_FOUND, "unknown_session")
        }
        SessionError::Forbidden(_) | SessionError::Rbac(lilith_auth::rbac::Error::Forbidden(_)) => {
            err(StatusCode::FORBIDDEN, "forbidden")
        }
        e => internal(e),
    }
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    match st.sessions.list(&st.store, s.user, s.user) {
        Ok(v) => {
            let rows: Vec<_> = v
                .iter()
                .map(|x| json!({ "id": x.id.to_string(), "label": x.label, "created_ms": x.created_ms, "last_seen_ms": x.last_seen_ms, "current": x.id == s.id }))
                .collect();
            json(StatusCode::OK, json!({ "sessions": rows }))
        }
        Err(e) => refused(e),
    }
}

async fn revoke(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    let Ok(id) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_session");
    };
    match st.sessions.revoke(&st.store, s.user, id) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => refused(e),
    }
}

async fn recovery(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    match st.setup.generate_recovery(&st.store, &ChainHook, &s) {
        Ok(r) => json(
            StatusCode::OK,
            json!({ "set": r.set.to_string(), "codes": r.codes }),
        ),
        Err(lilith_auth::setup::Error::StepUp) => Refusal::StepUp.into_response(),
        Err(e) => internal(e),
    }
}
