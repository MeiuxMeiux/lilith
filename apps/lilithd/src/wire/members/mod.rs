//! W5-08: A2-09 members mounted in lilithd (non-`/p/` routes, listed in `perms::ROUTES`).
//! - `GET|POST /admin/api/auth/sign-up/begin`: GET hands out the Anansi form fields, POST
//!   (form-urlencoded) starts a sign-up behind the full public-form stack + kernel limiter;
//!   `POST .../sign-up/finish` (JSON) stores the passkey (Anansi `auth` + limiter). Both
//!   answer 404 while sign-up is off (read live). No session is issued: sign in next.
//! - `GET|PUT /admin/api/account/profile` (session, CSRF on PUT); `DELETE /admin/api/account`
//!   (CSRF + fresh step-up, else 403 `step_up`): soft delete, sessions revoked, scrub queued.
//! - `GET|PUT /admin/api/settings/sign-up`: the switch, `settings.edit` checked live.
//! - [`jobs::tick`]: re-enqueue pending scrubs, run them, sweep stale sign-ups (per minute).

mod admin;
pub mod jobs;
mod own;
mod signup;

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::Response;
use axum::Router;
use lilith_auth::members::{self, Error, Members};
use lilith_auth::rbac;
use lilith_auth::webauthn::SystemClock;
use lilith_store::Conn;

use crate::state::{err, internal, AppState};

/// The members service over the app's passkeys.
pub fn service(st: &AppState) -> Members {
    Members::new(st.passkeys.clone(), Arc::new(SystemClock))
}

/// Every member route, stateful; also spawns the per-minute [`jobs::tick`] when a tokio
/// runtime is current (none = no ticker, so building routes never panics).
pub fn routes(st: AppState) -> Router {
    jobs::spawn(st.clone());
    Router::new()
        .merge(signup::routes())
        .merge(own::routes())
        .merge(admin::routes())
        .with_state(st)
}

/// Member events into the K1-07 chain, by kind only (no event carries PII).
#[derive(Debug, Clone, Copy)]
pub struct Hook;

impl members::AuditHook for Hook {
    fn record(&self, c: &Conn<'_>, e: &members::Event) -> lilith_store::Result<()> {
        let d = format!("{e:?}");
        let kind = d.split(|ch: char| !ch.is_ascii_alphanumeric()).next();
        let action = format!("members.{}", kind.unwrap_or("event"));
        let data = serde_json::json!({ "event": d }).to_string();
        crate::audit::append_on(c, "members", &action, "members", &data)
    }
}

/// A typed member refusal as an HTTP answer (fixed codes, never user input).
pub(crate) fn refused(e: Error) -> Response {
    let (code, what) = match e {
        Error::SignupsClosed | Error::Unknown => (StatusCode::NOT_FOUND, "not_found"),
        Error::BadHandle(_) | Error::Reserved => (StatusCode::UNPROCESSABLE_ENTITY, "bad_handle"),
        Error::HandleTaken => (StatusCode::CONFLICT, "handle_taken"),
        Error::BadName => (StatusCode::UNPROCESSABLE_ENTITY, "bad_name"),
        Error::BadEmail => (StatusCode::UNPROCESSABLE_ENTITY, "bad_email"),
        Error::BadBio => (StatusCode::UNPROCESSABLE_ENTITY, "bad_bio"),
        Error::BadAvatar => (StatusCode::UNPROCESSABLE_ENTITY, "bad_avatar"),
        Error::NotYourCeremony | Error::Passkey(_) => (StatusCode::BAD_REQUEST, "passkey_refused"),
        Error::StepUp => (StatusCode::FORBIDDEN, "step_up"),
        Error::NotMember => (StatusCode::FORBIDDEN, "not_member"),
        Error::Rbac(rbac::Error::Forbidden(_) | rbac::Error::UnknownUser(_)) => {
            (StatusCode::FORBIDDEN, "forbidden")
        }
        e => return internal(e),
    };
    err(code, what)
}
