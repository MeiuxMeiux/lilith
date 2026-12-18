//! OH-40: remove a helper (lilith-auth `rbac::remove_user`: a soft delete, so their
//! sessions and agent keys hold nothing from the next call on). Needs users.manage, CSRF
//! and a fresh step-up. Another owner leaves only by the 24 h notice in
//! `people_owner.rs` (409 `owner_removal_required`); nobody removes themselves (409 `self`).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::delete;
use axum::Router;
use lilith_auth::rbac::{self, Error as RbacError};
use lilith_auth::session::http::{CsrfGuard, RequireStepUp};
use lilith_store::Ulid;
use serde_json::json;

use crate::audit::ChainHook;
use crate::perms::role_with;
use crate::state::{err, json, AppState};

/// Rows for `perms::table()` (chained there; `perms_routes.rs` is at its line cap).
pub const REMOVE_ROUTES: &str = "\
DELETE /admin/api/users/{id} perm:users.manage";

const DELAYED: &str = "owner_removal_required";
const SELF: &str = "self";

pub fn routes() -> Router<AppState> {
    Router::new().route("/admin/api/users/{id}", delete(remove))
}

async fn remove(
    State(st): State<AppState>,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, "users.manage") {
        return *r;
    }
    let Ok(user) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_user");
    };
    match rbac::in_tx(&st.store, |c| {
        let role = rbac::role_of(c, user)?;
        if user == s.user {
            return Err(RbacError::Invalid(SELF.into()));
        }
        if role == rbac::OWNER {
            return Err(RbacError::Invalid(DELAYED.into()));
        }
        rbac::remove_user(c, &ChainHook, s.user, user)
    }) {
        Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
        Err(RbacError::Invalid(w)) if w == DELAYED => err(StatusCode::CONFLICT, DELAYED),
        Err(RbacError::Invalid(w)) if w == SELF => err(StatusCode::CONFLICT, SELF),
        Err(e) => super::rbac_refused(e),
    }
}
