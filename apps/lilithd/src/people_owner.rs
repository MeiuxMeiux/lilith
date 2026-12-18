//! Co-owner routes (lilith-auth `setup/owner_*.rs` holds every rule; these only map).
//! Owner invites go through `POST /admin/api/invites` with `role: "owner"`. A pending
//! owner removal is readable by its target and by owners; POST starts it, or applies it
//! once due (24 h); the target or the starter DELETEs it. Step-up refusals come back as
//! the house 401 `step_up_required`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use lilith_auth::rbac;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_auth::setup::{Error as SetupError, Removal};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::audit::ChainHook;
use crate::state::{err, internal, json, AppState};

/// Rows for `perms::table()` (chained there; `perms_routes.rs` is at its line cap).
pub const OWNER_ROUTES: &str = "\
GET /admin/api/users/{id}/owner-removal session:the target or a live owner
POST /admin/api/users/{id}/owner-removal session:live owner + users.manage, CSRF, step-up (start; apply once due)
DELETE /admin/api/users/{id}/owner-removal session:the target or the starter, CSRF
DELETE /admin/api/owner-invites/{id} session:live owner + users.invite, CSRF, step-up";

const REMOVAL: &str = "/admin/api/users/{id}/owner-removal";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(REMOVAL, get(show).post(start).delete(cancel))
        .route("/admin/api/owner-invites/{id}", delete(revoke))
}

/// Map a co-owner refusal to the house answers.
pub(super) fn refused(e: SetupError) -> Response {
    match e {
        SetupError::StepUp => Refusal::StepUp.into_response(),
        SetupError::OwnerInvite => err(StatusCode::FORBIDDEN, "owner_invite"),
        SetupError::OwnerInviteCap => err(StatusCode::TOO_MANY_REQUESTS, "owner_invite_cap"),
        SetupError::RemovalPending => err(StatusCode::CONFLICT, "removal_pending"),
        SetupError::RemovalNotDue => err(StatusCode::CONFLICT, "removal_not_due"),
        SetupError::Unknown => err(StatusCode::NOT_FOUND, "unknown"),
        SetupError::Used => err(StatusCode::CONFLICT, "used"),
        SetupError::Rbac(rbac::Error::Invalid(_)) => err(StatusCode::CONFLICT, "not_another_owner"),
        SetupError::Rbac(e) => super::rbac_refused(e),
        e => internal(e),
    }
}

fn shown(p: Option<Removal>) -> Value {
    let p = p.map(|r| {
        json!({ "id": r.id.to_string(), "by": r.actor.to_string(), "to_role": r.to_role, "due_ms": r.due_ms })
    });
    json!({ "pending": p })
}

async fn show(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    let Ok(target) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_user");
    };
    if s.user != target {
        match st.store.read(|c| Ok(rbac::role_of(c, s.user))) {
            Ok(Ok(r)) if r == rbac::OWNER => {}
            Ok(_) => return err(StatusCode::FORBIDDEN, "forbidden"),
            Err(e) => return internal(e),
        }
    }
    match st.setup.owner_removal(&st.store, target) {
        Ok(p) => json(StatusCode::OK, shown(p)),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
struct Start {
    to_role: Option<String>,
}

async fn start(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Start>,
) -> Response {
    let Ok(target) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_user");
    };
    let me = (s.user, s.stepped_up());
    let (store, hook) = (&st.store, &ChainHook);
    match st.setup.owner_removal(store, target) {
        Ok(Some(_)) => match st.setup.apply_owner_removal(store, hook, me, target) {
            Ok(()) => json(StatusCode::OK, json!({ "done": true })),
            Err(e) => refused(e),
        },
        Ok(None) => {
            let to = b.to_role.as_deref().unwrap_or("admin");
            match st.setup.start_owner_removal(store, hook, me, target, to) {
                Ok(r) => json(StatusCode::ACCEPTED, shown(Some(r))),
                Err(e) => refused(e),
            }
        }
        Err(e) => refused(e),
    }
}

async fn cancel(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    let Ok(target) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_user");
    };
    let (store, hook) = (&st.store, &ChainHook);
    match st.setup.cancel_owner_removal(store, hook, s.user, target) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => refused(e),
    }
}

async fn revoke(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    let Ok(invite) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown");
    };
    let (store, hook, up) = (&st.store, &ChainHook, s.stepped_up());
    match st
        .setup
        .revoke_owner_invite(store, hook, s.user, up, invite)
    {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(e) => refused(e),
    }
}
