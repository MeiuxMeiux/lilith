//! The starter routes (see the module doc in `mod.rs`).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_kernel::plugins::Error;
use serde_json::{json, Value};

use super::apply::{apply, Refused};
use crate::perms::role_with;
use crate::plugins::PERM;
use crate::state::{err, internal, json, AppState};

/// Rows for `perms::table()`.
pub const ROUTES: &str = "\
GET /admin/api/starters perm:plugins.manage
POST /admin/api/starters/{id} perm:plugins.manage";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/starters", get(list))
        .route("/admin/api/starters/{id}", post(run))
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let all = match super::all() {
        Ok(a) => a,
        Err(e) => return internal(e),
    };
    let rows: Vec<Value> = (all.iter())
        .map(|s| {
            let missing = s.missing(|p| st.plugins.manifest(p).is_some());
            json!({
                "id": s.id, "name": s.name, "note": s.note, "plugins": s.plugins,
                "skin": s.skin, "available": missing.is_empty(), "missing": missing,
            })
        })
        .collect();
    json(StatusCode::OK, json!({ "starters": rows }))
}

async fn run(
    State(st): State<AppState>,
    Path(id): Path<String>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let starter = match super::get(&id) {
        Ok(Some(x)) => x,
        Ok(None) => return err(StatusCode::NOT_FOUND, "not_found"),
        Err(e) => return internal(e),
    };
    if !s.stepped_up() {
        return Refusal::StepUp.into_response();
    }
    let actor = s.user.to_string();
    crate::heavy::respond(st.heavy.clone(), move || {
        match apply(&st, &starter, &actor) {
            Ok(a) => json(StatusCode::OK, json!(a)),
            Err(Refused::Unavailable(m)) => json(
                StatusCode::CONFLICT,
                json!({ "error": "unavailable", "missing": m }),
            ),
            Err(Refused::Plugin(p, Error::Hook { .. })) => {
                tracing::warn!(plugin = %p, "starter: plugin enable refused by its hook");
                err(StatusCode::UNPROCESSABLE_ENTITY, "enable_refused")
            }
            Err(Refused::Plugin(p, e)) => internal(format!("{p}: {e}")),
            Err(Refused::Other(e)) => internal(e),
        }
    })
    .await
}
