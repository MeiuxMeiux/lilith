//! Plugin catalog, enable/disable and the pack endpoints (P4-02 / P4-05 shapes).
//!
//! - GET  /admin/api/plugins -> `{plugins:[{id,name,version,kind,enabled,requires,
//!   capabilities,egress,secrets,budget,permissions}]}` (`secrets` are names: the keys panel
//!   joins them; `permissions` are `{id, default_roles}`: the card previews grants, P11).
//! - PUT  /admin/api/plugins/{id} `{enabled}` and POST .../{id}/toggle (`{enabled}` or flip):
//!   enabling is an install, so it needs a fresh step-up; dependency refusals are 409.
//!   The switch runs under `crate::heavy` (blocking pool, 503 `busy` past the budget).
//! - Each switch appends `plugin.enable` / `plugin.disable` (actor, target id, `{version,
//!   outcome}`) to the audit chain inside the switch's own transaction (BETA-PL-01); a hook
//!   refusal writes one `plugin.enable` row, outcome `refused` (the hook runs before the switch).
//! - Packs: `/admin/api/packs*` live in `crate::packs` (W1-10b), merged here.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_kernel::plugins::state::Switch;
use lilith_kernel::plugins::Error;
use lilith_store::Conn;
use serde_json::{json, Value};

use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

/// RBAC permission for plugins and packs.
pub const PERM: &str = "plugins.manage";

#[cfg(feature = "content")]
#[path = "starters/mod.rs"]
pub mod starters; // HEARTH-04

pub fn routes() -> Router<AppState> {
    let r = Router::new()
        .route("/admin/api/plugins", get(list))
        .route("/admin/api/plugins/{id}", put(set))
        .route("/admin/api/plugins/{id}/toggle", post(set))
        .merge(crate::packs::routes());
    #[cfg(feature = "content")]
    let r = r.merge(starters::routes());
    r
}

fn entry(st: &AppState, id: &str) -> Result<Option<Value>, Error> {
    let Some(m) = st.plugins.manifest(id) else {
        return Ok(None);
    };
    let budget = m
        .budget
        .as_ref()
        .map(|b| json!({ "unit": b.unit, "cap": b.default_cap }));
    let perms: Vec<Value> = (m.permissions.iter())
        .map(|p| json!({ "id": p.id, "default_roles": p.default_roles }))
        .collect();
    Ok(Some(json!({
        "id": m.id, "name": m.name, "version": m.version, "kind": m.kind,
        "enabled": st.plugins.is_enabled(id)?, "requires": m.requires,
        "capabilities": m.capabilities, "egress": m.egress, "secrets": m.secrets,
        "budget": budget, "permissions": perms,
    })))
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let all: Result<Vec<Value>, Error> = st
        .plugins
        .ids()
        .iter()
        .filter_map(|id| entry(&st, id).transpose())
        .collect();
    match all {
        Ok(v) => json(StatusCode::OK, json!({ "plugins": v })),
        Err(e) => internal(e),
    }
}

async fn set(
    State(st): State<AppState>,
    Path(id): Path<String>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    body: axum::body::Bytes,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let Ok(current) = st.plugins.is_enabled(&id) else {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "internal");
    };
    if st.plugins.manifest(&id).is_none() {
        return err(StatusCode::NOT_FOUND, "not_found");
    }
    let asked: Option<bool> = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v.get("enabled").and_then(Value::as_bool));
    let on = asked.unwrap_or(!current);
    if on && !s.stepped_up() {
        return Refusal::StepUp.into_response();
    }
    let actor = s.user.to_string();
    crate::heavy::respond(st.heavy.clone(), move || switch(&st, &id, on, &actor)).await
}

/// Migrations, snapshot, hook, audit: the heavy part, on the blocking pool (crate::heavy).
fn switch(st: &AppState, id: &str, on: bool, actor: &str) -> Response {
    let audit = |c: &Conn<'_>, sw: Switch<'_>| chain(c, actor, sw);
    let done = if on {
        st.plugins.enable_with(id, &audit)
    } else {
        st.plugins.disable_with(id, &audit)
    };
    match done {
        Ok(()) => match entry(st, id) {
            Ok(Some(v)) => json(StatusCode::OK, v),
            Ok(None) => err(StatusCode::NOT_FOUND, "not_found"),
            Err(e) => internal(e),
        },
        Err(
            Error::DependencyDisabled { .. }
            | Error::RequiredBy { .. }
            | Error::MissingDependency { .. },
        ) => err(StatusCode::CONFLICT, "dependency"),
        Err(Error::Unknown(_)) => err(StatusCode::NOT_FOUND, "not_found"),
        Err(e @ Error::Hook { .. }) => {
            tracing::warn!(error = %e, "plugin enable refused by its hook");
            err(StatusCode::UNPROCESSABLE_ENTITY, "enable_refused")
        }
        Err(e) => internal(e),
    }
}

/// The audit row for one committed switch (no secrets or settings: id, version, outcome).
pub(crate) fn chain(c: &Conn<'_>, actor: &str, sw: Switch<'_>) -> lilith_store::Result<()> {
    let action = if sw.on || sw.outcome == "refused" {
        "plugin.enable"
    } else {
        "plugin.disable"
    };
    let data = json!({ "version": sw.version, "outcome": sw.outcome }).to_string();
    crate::audit::append_on(c, actor, action, sw.id, &data)
}
