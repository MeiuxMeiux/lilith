//! Cookie sessions, rotation, expiry, CSRF and step-up (card A2-04).
//!
//! - Cookie: `__Host-lilith_session`, `Path=/; Secure; HttpOnly; SameSite=Lax`, no
//!   `Domain`. The token is 32 random bytes; only a tagged SHA-256 is stored.
//! - Rotation: sign-in always issues a new session (and kills the one it replaces);
//!   a step-up and any privilege change swap the token, so the old one dies at once.
//!   SEC-A12: the replaced token keeps a short grace ([`Policy::grace_ms`], default 10 s)
//!   so in-flight requests on the old cookie don't 401; a grace token is never rotated
//!   again, never counts as stepped up and cannot step up ([`Error::Grace`]).
//!   A privilege change made elsewhere (role change, permission grant/revoke, extra
//!   role grant/revoke/scope/expiry, default grant, by an admin) is caught on the next request: the stored privilege fingerprint differs
//!   from the live one, so the session rotates and its step-up is cleared.
//! - RBAC stays live: the fingerprint only triggers rotation, it never grants anything.
//! - Expiry: idle ([`Policy::idle_ms`]) and absolute ([`Policy::absolute_ms`]), judged
//!   by an injectable [`Clock`].
//! - CSRF: per session, derived from the token ([`csrf_for`]), compared in constant time.
//! - Step-up: a fresh passkey assertion (A2-02 [`SignIn`](crate::webauthn::SignIn)) recorded on the session,
//!   valid for [`STEP_UP_MS`].
//! - [`http`] holds the axum layer and the `RequireSession`, `RequireStepUp`, `CsrfGuard`
//!   extractors. Session list and revoke are in `manage`; revoke kills immediately.

mod elevate;
pub mod http;
mod manage;
mod ops;
mod privilege;
mod rows;
mod schema;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_grace;
#[cfg(test)]
mod tests_http;
#[cfg(test)]
mod tests_http_rotate;
#[cfg(test)]
mod tests_manage;
#[cfg(test)]
mod tests_rig;
mod token;
mod types;

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};

use crate::webauthn::Clock;

pub use manage::SessionInfo;
pub use schema::{migrations, PLUGIN};
pub use token::{
    clear_cookie, csrf_for, ct_eq, from_cookie_header, set_cookie, COOKIE, CSRF_HEADER,
};
pub use types::{Issued, Session};

/// How long a step-up assertion counts as fresh: 5 minutes.
pub const STEP_UP_MS: i64 = 5 * 60 * 1000;

/// Session lifetimes, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// Dies after this long without a request.
    pub idle_ms: i64,
    /// Dies this long after sign-in, whatever happens (rotation keeps the start).
    pub absolute_ms: i64,
    /// How long a just-rotated token still resolves (SEC-A12); 0 kills it at once.
    pub grace_ms: i64,
}

impl Default for Policy {
    /// 30 minutes idle, 12 hours absolute, 10 seconds rotation grace.
    fn default() -> Self {
        Self {
            idle_ms: 30 * 60 * 1000,
            absolute_ms: 12 * 60 * 60 * 1000,
            grace_ms: 10 * 1000,
        }
    }
}

/// Session errors. Every refusal is typed; the HTTP layer maps them to 401/403.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("rbac: {0}")]
    Rbac(#[from] crate::rbac::Error),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("no such session (unknown, rotated, revoked or user removed)")]
    Unknown,
    #[error("session idle too long")]
    Idle,
    #[error("session past its absolute lifetime")]
    Absolute,
    #[error("a just-rotated (grace) token cannot rotate or step up")]
    Grace,
    #[error("step-up assertion is for a different user")]
    WrongUser,
    #[error("unknown session {0}")]
    UnknownSession(Ulid),
    #[error("forbidden: {0}")]
    Forbidden(&'static str),
}

/// Session result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The session service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Sessions {
    clock: Arc<dyn Clock>,
    policy: Policy,
}

impl Sessions {
    pub fn new(policy: Policy, clock: Arc<dyn Clock>) -> Self {
        Self { clock, policy }
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub(crate) fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("session refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}
