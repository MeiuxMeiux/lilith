//! W3-05c: the role matrix. `GET /admin/api/roles` (roles.manage, live) returns every
//! registered active permission and every role with its live perms and builtin flag
//! (the owner's `*` shown as every perm). Writes go through the rbac fns only, which
//! check roles.manage, refuse built-in roles and audit the change; they also need CSRF
//! and a fresh step-up. `POST` copies a preset into a new custom role; `PUT`/`DELETE`
//! grant or revoke one perm on a custom role. A built-in edit is 409 `builtin_role`.
//! There is no delete route: roles are never dropped.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, put};
use axum::{Json, Router};
use lilith_auth::rbac::{self, Error as RbacError};
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use lilith_store::Conn;
use serde::Deserialize;
use serde_json::json;

use crate::audit::ChainHook;
use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

/// The permission every route here needs (rbac checks it again on each write).
pub const MANAGE: &str = "roles.manage";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/roles", get(matrix).post(copy))
        .route(
            "/admin/api/roles/{name}/perms/{perm}",
            put(grant).delete(revoke),
        )
}

fn refused(e: RbacError) -> Response {
    match e {
        RbacError::Forbidden(_) => err(StatusCode::FORBIDDEN, "forbidden"),
        RbacError::BuiltinRole(_) => err(StatusCode::CONFLICT, "builtin_role"),
        RbacError::RoleExists(_) => err(StatusCode::CONFLICT, "role_exists"),
        RbacError::UnknownRole(_) => err(StatusCode::NOT_FOUND, "unknown_role"),
        RbacError::Invalid(_) => err(StatusCode::BAD_REQUEST, "invalid"),
        e => internal(e),
    }
}

/// Every role as (name, builtin, perms), the owner's `*` expanded to `all`.
type Role = (String, bool, Vec<String>);
fn table(c: &Conn<'_>, all: &[String]) -> rbac::Result<Vec<Role>> {
    let out = rbac::roles(c)?.into_iter().map(|(name, perms)| {
        let builtin = rbac::BUILTIN.iter().any(|b| b.0 == name);
        let perms = match perms.iter().any(|p| p == "*") {
            true => all.to_vec(),
            false => perms.into_iter().filter(|p| all.contains(p)).collect(),
        };
        (name, builtin, perms)
    });
    Ok(out.collect())
}

async fn matrix(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, MANAGE) {
        return *r;
    }
    let read = st
        .store
        .read(|c| Ok(rbac::active_permissions(c).and_then(|all| table(c, &all).map(|t| (all, t)))));
    let (perms, roles) = match read {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return refused(e),
        Err(e) => return internal(e),
    };
    let roles: Vec<_> = roles
        .into_iter()
        .map(|(name, builtin, perms)| json!({ "name": name, "builtin": builtin, "perms": perms }))
        .collect();
    json(StatusCode::OK, json!({ "perms": perms, "roles": roles }))
}

#[derive(Deserialize)]
struct Copy {
    from: String,
    name: String,
}

/// Copy a preset (any role) into a new custom role holding the same live perms.
async fn copy(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Json(b): Json<Copy>,
) -> Response {
    let made = rbac::in_tx(&st.store, |c| {
        let all = rbac::active_permissions(c)?;
        let Some((_, _, perms)) = table(c, &all)?.into_iter().find(|r| r.0 == b.from) else {
            return Err(RbacError::UnknownRole(b.from.clone()));
        };
        let perms: Vec<&str> = perms.iter().map(String::as_str).collect();
        rbac::create_role(c, &ChainHook, s.user, &b.name, &perms)
    });
    match made {
        Ok(()) => json(StatusCode::CREATED, json!({ "name": b.name })),
        Err(e) => refused(e),
    }
}

async fn grant(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Path((name, perm)): Path<(String, String)>,
) -> Response {
    let r = rbac::in_tx(&st.store, |c| {
        rbac::grant_perm(c, &ChainHook, s.user, &name, &perm)
    });
    done(r, true)
}

async fn revoke(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Path((name, perm)): Path<(String, String)>,
) -> Response {
    let r = rbac::in_tx(&st.store, |c| {
        rbac::revoke_perm(c, &ChainHook, s.user, &name, &perm)
    });
    done(r, false)
}

fn done(r: rbac::Result<()>, on: bool) -> Response {
    match r {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true, "held": on })),
        Err(e) => refused(e),
    }
}
