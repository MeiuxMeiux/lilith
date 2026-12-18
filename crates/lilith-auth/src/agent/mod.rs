//! Agent tokens and scopes (card A2-08).
//!
//! - Minted by a live user holding [`MINT`] with a fresh step-up (A2-04); the token is
//!   returned once ([`Minted`], `Debug` hides it) and stored only as a tagged SHA-256
//!   with a public lookup prefix. Every token expires ([`TTL_MS`] bounds).
//! - Scopes come from the closed [`Scope`] enum. Secrets, passkeys, budgets and roles
//!   have no variant; naming them is a typed [`Error::ForbiddenScope`]. The minter must
//!   hold every granted scope's permission, and keeps holding it: each use re-checks
//!   the minter live, so a demoted or removed minter's tokens lose those scopes at once.
//! - The principal is non-human ([`Principal`] is not a session and never becomes one);
//!   it travels as `Authorization: Bearer lat_...`, which human-only gates refuse.
//! - Use: prefix lookup, constant-time hash compare (an unknown prefix still hashes and
//!   compares), then revoked / expired / scope / minter checks. Revoke works on the
//!   next request. Failures write nothing (no write amplification by bad tokens).
//! - Audit: mint and revoke always; use updates `last_used_ms` every time and records
//!   [`Event::Used`] at most once per token per [`AUDIT_EVERY_MS`] (noise cap).

mod error;
mod list;
mod mint;
mod schema;
mod scope;
#[cfg(test)]
mod tests_mint;
#[cfg(test)]
mod tests_precheck;
#[cfg(test)]
mod tests_rig;
#[cfg(test)]
mod tests_scope;
#[cfg(test)]
mod tests_use;
mod token;
mod verify;

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};

use crate::webauthn::Clock;

pub use error::{Error, Result};
pub use list::TokenInfo;
pub use mint::Minted;
pub use schema::{migrations, PLUGIN};
pub use scope::{Scope, FORBIDDEN};
pub use token::{from_auth_header, SCHEME, TAG};

/// Permission a user needs to mint, list or revoke agent tokens (rbac v2, A2-10).
pub const MINT: &str = "agents.manage";
/// Pre-v2 mint permission, still accepted for one version; drop it after that.
pub const MINT_LEGACY: &str = "users.manage";
/// Shortest and longest token lifetime: 1 minute to 365 days.
pub const TTL_MS: (i64, i64) = (60 * 1000, 365 * 24 * 60 * 60 * 1000);
/// At most one [`Event::Used`] per token per minute.
pub const AUDIT_EVERY_MS: i64 = 60 * 1000;

/// One mint, revoke or (rate-limited) use. Never holds the token or its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Minted {
        actor: Ulid,
        id: Ulid,
        prefix: String,
        scopes: Vec<Scope>,
        expires_ms: i64,
    },
    Revoked {
        actor: Ulid,
        id: Ulid,
    },
    Used {
        id: Ulid,
        scope: Scope,
    },
}

/// Receives every event; writes on `c`, inside the change's transaction.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}

/// A verified agent for one request. Not a session; holds no secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub token: Ulid,
    pub minted_by: Ulid,
    pub scope: Scope,
}

/// The agent-token service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Agents {
    clock: Arc<dyn Clock>,
}

impl Agents {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("agent refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// Live permission check mapped into this module's errors.
/// [`MINT`] is also met by [`MINT_LEGACY`] for one version.
fn holds(c: &Conn<'_>, user: Ulid, perm: &str) -> Result<bool> {
    let legacy = perm == MINT && rbac_can(c, user, MINT_LEGACY)?;
    Ok(legacy || rbac_can(c, user, perm)?)
}

fn rbac_can(c: &Conn<'_>, user: Ulid, perm: &str) -> Result<bool> {
    crate::rbac::can(c, user, perm).map_err(|e| match e {
        crate::rbac::Error::Store(e) => Error::Store(e),
        other => Error::Forbidden(other.to_string()),
    })
}
