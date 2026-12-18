//! W1-30: people, roles and invites for the account panel. `GET /admin/api/users`
//! needs `users.view` (live) and returns `me` (id, role, live perms), every role with
//! its perms, and the live users. A role change needs `users.manage` (lilith-auth
//! checks it, plus the owner rules) and a fresh step-up: it is a privilege change.
//! An invite needs `users.invite` and every perm of the role it grants; role `owner` is
//! a co-owner invite (live owner only). Another owner is never demoted here (409
//! `owner_removal_required`): that is the 24 h owner-removal flow in `people_owner.rs`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use lilith_auth::rbac::{self, Error as RbacError};
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use lilith_auth::setup::Error as SetupError;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::audit::ChainHook;
use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

#[path = "people_owner.rs"]
mod owner;
pub use owner::OWNER_ROUTES;
#[path = "people_remove.rs"]
mod remove;
pub use remove::REMOVE_ROUTES;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/users", get(list))
        .route("/admin/api/users/{id}/role", put(set_role))
        .route("/admin/api/invites", post(invite))
        .merge(owner::routes())
        .merge(remove::routes())
}

fn rbac_refused(e: RbacError) -> Response {
    match e {
        RbacError::Forbidden(_) | RbacError::OwnerOnly => err(StatusCode::FORBIDDEN, "forbidden"),
        RbacError::LastOwner => err(StatusCode::CONFLICT, "last_owner"),
        RbacError::UnknownRole(_) => err(StatusCode::NOT_FOUND, "unknown_role"),
        RbacError::UnknownUser(_) => err(StatusCode::NOT_FOUND, "unknown_user"),
        e => internal(e),
    }
}

type Snapshot = (
    Vec<String>,
    Vec<(String, Vec<String>)>,
    Vec<(Ulid, String, String)>,
);

/// The caller's perms, every role with its perms, and the live users, in one read.
fn snapshot(c: &lilith_store::Conn<'_>, user: Ulid) -> rbac::Result<Snapshot> {
    Ok((
        rbac::perms_of(c, user)?,
        rbac::roles(c)?,
        rbac::live_users(c)?,
    ))
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    let role = match role_with(&st, s.user, "users.view") {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let read = st.store.read(|c| Ok(snapshot(c, s.user)));
    let (perms, roles, users) = match read {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return rbac_refused(e),
        Err(e) => return internal(e),
    };
    let roles: Vec<_> = roles
        .into_iter()
        .map(|(name, perms)| json!({ "name": name, "perms": perms }))
        .collect();
    let users: Vec<_> = users
        .into_iter()
        .map(|(id, name, role)| json!({ "id": id.to_string(), "name": name, "role": role }))
        .collect();
    let me = json!({ "id": s.user.to_string(), "role": role, "perms": perms });
    json(
        StatusCode::OK,
        json!({ "me": me, "roles": roles, "users": users }),
    )
}

const DELAYED: &str = "owner_removal_required";

#[derive(Deserialize)]
struct Role {
    role: String,
}

async fn set_role(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Role>,
) -> Response {
    let Ok(user) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_user");
    };
    match rbac::in_tx(&st.store, |c| {
        let other_owner = user != s.user && rbac::role_of(c, user)? == rbac::OWNER;
        if other_owner && b.role != rbac::OWNER {
            return Err(RbacError::Invalid(DELAYED.into()));
        }
        rbac::set_role(c, &ChainHook, s.user, user, &b.role)
    }) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(RbacError::Invalid(w)) if w == DELAYED => err(StatusCode::CONFLICT, DELAYED),
        Err(e) => rbac_refused(e),
    }
}

#[derive(Deserialize)]
struct Invite {
    role: String,
    ttl_ms: i64,
}

async fn invite(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Invite>,
) -> Response {
    match st.setup.mint_invite(
        &st.store,
        &ChainHook,
        s.user,
        s.stepped_up(),
        &b.role,
        b.ttl_ms,
    ) {
        Ok(m) => json(
            StatusCode::OK,
            json!({ "id": m.id.to_string(), "token": m.token, "expires_ms": m.expires_ms }),
        ),
        Err(SetupError::BadTtl) => err(StatusCode::BAD_REQUEST, "bad_ttl"),
        Err(e) => owner::refused(e),
    }
}
