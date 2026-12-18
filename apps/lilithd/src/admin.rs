//! GET /admin/api/nav, PUT /admin/api/nav/landing, GET /admin/api/panels/{id}.
//!
//! The catalog = the built-in panels (the shell has no static nav) plus the panels of
//! enabled plugins, read live from `kernel_plugins` on every request. A plugin panel's
//! tag is `li-<plugin>` when the panel id is the plugin id's last segment, otherwise
//! `li-<plugin>-<panel>`; its nav id is `<plugin>-<panel>` unless that would collide.
//! A `[[nav]]` entry with the panel's id adds registry fields and names its space; a
//! plugin panel without a perm is gated by `plugins.manage` (fail closed).
//! W3-05a (Ariadne): the document lists only the spaces and panels the user may open
//! (`rbac::can_on`, live), the landing space and whether a rail is needed; a user with
//! no space gets 403 `no_spaces`. A panel's own URL refuses what the nav hides.

#[path = "admin_audit.rs"]
pub mod audit;
#[path = "admin_catalog.rs"]
mod catalog;
#[path = "admin_gate.rs"]
pub mod gate;
#[path = "admin_roles.rs"]
pub mod roles;
#[path = "admin_spaces.rs"]
pub mod spaces;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, put};
use axum::{Json, Router};
use lilith_auth::rbac;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use serde::Deserialize;
use serde_json::json;

pub use catalog::{catalog, BUILTIN};
pub use gate::migration as landing_migration;
use spaces::View;

use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/nav", get(nav))
        .route("/admin/api/nav/landing", put(landing))
        .route("/admin/api/panels/{id}", get(panel))
        .merge(roles::routes())
        .merge(audit::routes())
}

/// The user's view; the error is the ready response (boxed: `Response` is large).
fn view_of(st: &AppState, user: lilith_store::Ulid) -> Result<View, Box<Response>> {
    let cat = catalog(st).map_err(|e| Box::new(internal(e)))?;
    match st.store.read(|c| Ok(gate::view_for(c, user, &cat))) {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(Box::new(internal(e))),
        Err(e) => Err(Box::new(internal(e))),
    }
}

async fn nav(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    let mut v = match view_of(&st, s.user) {
        Ok(View::Shell(v)) => v,
        Ok(View::None) => return err(StatusCode::FORBIDDEN, "no_spaces"),
        Err(r) => return *r,
    };
    match st.store.read(|c| Ok(rbac::perms_of(c, s.user))) {
        Ok(Ok(perms)) => v["perms"] = json!(perms),
        Ok(Err(e)) => return internal(e),
        Err(e) => return internal(e),
    }
    (v["product"], v["user"]) = (json!(st.title), json!(s.user.to_string()));
    json(StatusCode::OK, v)
}

#[derive(Deserialize)]
struct Landing {
    space: String,
}

/// Re-pin the user's landing space; only a space they can see right now.
async fn landing(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Landing>,
) -> Response {
    let shown = match view_of(&st, s.user) {
        Ok(View::Shell(v)) => v["spaces"]
            .as_array()
            .is_some_and(|l| l.iter().any(|x| x["id"] == b.space)),
        Ok(View::None) => return err(StatusCode::FORBIDDEN, "no_spaces"),
        Err(r) => return *r,
    };
    if !shown {
        return err(StatusCode::NOT_FOUND, "unknown_space");
    }
    match st.store.write(|c| Ok(gate::set_pin(c, s.user, &b.space))) {
        Ok(Ok(())) => json(StatusCode::OK, json!({ "landing": b.space })),
        Ok(Err(e)) => internal(e),
        Err(e) => internal(e),
    }
}

/// A panel's descriptor, only when the user may open it now: the URL refuses exactly
/// what the nav hides (403 for a known panel, 404 for an unknown one).
async fn panel(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    let v = match view_of(&st, s.user) {
        Ok(View::Shell(v)) => v,
        Ok(View::None) => return err(StatusCode::FORBIDDEN, "no_spaces"),
        Err(r) => return *r,
    };
    if let Some(p) = v["panels"]
        .as_array()
        .and_then(|l| l.iter().find(|p| p["id"] == id.as_str()))
    {
        return json(StatusCode::OK, p.clone());
    }
    let known = catalog(&st).is_ok_and(|c| c.panels.iter().any(|p| p["id"] == id.as_str()));
    match known {
        true => err(StatusCode::FORBIDDEN, "forbidden"),
        false => err(StatusCode::NOT_FOUND, "unknown_panel"),
    }
}
