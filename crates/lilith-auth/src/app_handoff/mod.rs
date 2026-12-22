//! App sign-in handoff (LILITH-R3-17): the passkey ceremony runs in the system browser and
//! the app ends up with a session, without ever seeing a credential.
//!
//! 1. [`AppHandoff::start`]: the app sends a PKCE S256 challenge, gets a one-time request
//!    token and opens the site's page with it (in the URL fragment).
//! 2. [`AppHandoff::approve`]: that page runs a FRESH passkey assertion (an existing browser
//!    session is not enough) and gets the app's link, [`REDIRECT`] plus a one-time code.
//! 3. [`AppHandoff::redeem`]: the app sends code + verifier and gets a session issued
//!    through [`Devices`], so removing that passkey ends the app's session too.
//!
//! The code works once, for [`Policy::code_ttl_ms`], and any redeem try burns it. Only
//! tagged hashes of the request token and the code are stored. The link target is a
//! constant: no caller names one. Approvals, redeems and refusals of a real code are audited.

mod approve;
mod error;
mod redeem;
mod schema;
mod start;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_refuse;
#[cfg(test)]
mod tests_rig;

use std::sync::Arc;

use lilith_store::{Conn, Ulid};

use crate::devices::Devices;
use crate::webauthn::Clock;
use error::in_tx;

pub use error::{Error, Result};
pub use schema::{migrations, PLUGIN};
pub use start::s256;

/// The only place an approved handoff may go: the app's own link. Never taken from a request.
pub const REDIRECT: &str = "lilith-app://sign-in";

/// Lifetimes and the start limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// How long the browser page may take to approve.
    pub request_ttl_ms: i64,
    /// How long the app may take to redeem the code.
    pub code_ttl_ms: i64,
    /// Sliding window for `per_ip`.
    pub window_ms: i64,
    /// Starts per client IP per window.
    pub per_ip: i64,
}

impl Default for Policy {
    /// 10 minutes to approve, 60 seconds to redeem, 20 starts per IP per 15 minutes.
    fn default() -> Self {
        Self {
            request_ttl_ms: 10 * 60 * 1000,
            code_ttl_ms: 60 * 1000,
            window_ms: 15 * 60 * 1000,
            per_ip: 20,
        }
    }
}

/// A started handoff. `Debug` never prints the token.
#[derive(Clone)]
pub struct Started {
    pub request: String,
    pub expires_ms: i64,
}

impl std::fmt::Debug for Started {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

/// One handoff step, as handed to the audit appender. Never holds a token or a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Approved {
        handoff: Ulid,
        user: Ulid,
        device: Ulid,
    },
    Redeemed {
        handoff: Ulid,
        user: Ulid,
        session: Ulid,
    },
    Refused {
        handoff: Ulid,
        user: Ulid,
        why: &'static str,
    },
}

/// Receives every event; writes on `c`, inside the step's transaction.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}

/// The handoff service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct AppHandoff {
    policy: Policy,
    clock: Arc<dyn Clock>,
    devices: Devices,
}

impl AppHandoff {
    pub fn new(policy: Policy, clock: Arc<dyn Clock>, devices: Devices) -> Self {
        Self {
            policy,
            clock,
            devices,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}
