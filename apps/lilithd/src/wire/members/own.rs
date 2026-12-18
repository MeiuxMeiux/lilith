//! The signed-in member's own profile and account deletion.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{delete, get};
use axum::{Json, Router};
use lilith_auth::members::ProfileEdit;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use serde::Deserialize;
use serde_json::json;

use super::{jobs, refused, service, Hook};
use crate::state::{internal, json, AppState};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/account/profile", get(read).put(edit))
        .route("/admin/api/account", delete(remove))
}

async fn read(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    match service(&st).profile(&st.store, s.user) {
        Ok(p) => json(
            StatusCode::OK,
            json!({ "handle": p.handle, "display_name": p.display_name, "bio": p.bio,
                    "avatar_key": p.avatar_key, "status": p.status }),
        ),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
struct Edit {
    display_name: String,
    #[serde(default)]
    bio: String,
    #[serde(default)]
    avatar_key: Option<String>,
}

async fn edit(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Edit>,
) -> Response {
    let e = ProfileEdit {
        display_name: b.display_name,
        bio: b.bio,
        avatar_key: b.avatar_key,
    };
    match service(&st).edit_profile(&st.store, &Hook, s.user, s.user, &e) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => refused(e),
    }
}

/// Soft delete (fresh step-up), every session revoked, then the scrub job is queued
/// (idempotency key = user id, so a repeat never queues a second one).
async fn remove(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    let job = match service(&st).delete(&st.store, &Hook, &s, s.user) {
        Ok(j) => j,
        Err(e) => return refused(e),
    };
    match jobs::enqueue(&st.store, &job) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => internal(e),
    }
}
