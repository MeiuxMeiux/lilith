//! The admin sign-up switch: `settings.edit`, checked live on read and on write.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use lilith_auth::members::signups_open;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use serde::Deserialize;
use serde_json::json;

use super::{refused, service, Hook};
use crate::perms::role_with;
use crate::state::{internal, json, AppState};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/admin/api/settings/sign-up", get(read).put(write))
}

async fn read(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, "settings.edit") {
        return *r;
    }
    match st.store.read(|c| Ok(signups_open(c))) {
        Ok(Ok(open)) => json(StatusCode::OK, json!({ "open": open })),
        Ok(Err(e)) => refused(e),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct Switch {
    open: bool,
}

async fn write(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Switch>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, "settings.edit") {
        return *r;
    }
    match service(&st).set_signups(&st.store, &Hook, s.user, b.open) {
        Ok(()) => json(StatusCode::OK, json!({ "open": b.open })),
        Err(e) => refused(e),
    }
}
