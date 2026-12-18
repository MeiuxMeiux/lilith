//! Magic-link sign-in for members (card DD-16), next to passkeys.
//!
//! - [`Magic::request`] takes an address and a client IP. It always does the same work:
//!   a fresh 32-byte token, its tagged SHA-256, one `magic_links` row (with `user_id`
//!   NULL when no live, active `member` owns the address), so the response and the work
//!   do not tell whether an account exists. Only [`Requested::link`] differs, and the
//!   caller mails it and answers every request with [`NEUTRAL`].
//! - Rate limits ([`Policy`]) count rows per address hash and per IP hash in a sliding
//!   window, known or not; over either is [`Error::Limited`] and writes nothing.
//! - Only hashes are stored: the token, the address and the IP never reach the database.
//! - [`Magic::redeem`] is one use: the row is burned (`used_ms`) on the first presentation
//!   whatever happens next; expired (15 minutes), unknown, used or orphaned links all fail
//!   as the same [`Error::Invalid`]. A session presented with the redeem is revoked and a
//!   new one issued (session fixation, as passkey sign-in).
//! - Admin-level accounts stay passkey-only: only a primary `member` gets a link. Extra
//!   run-scoped grants ([`run_roles`]) on that member still apply, live.

mod redeem;
mod request;
pub mod run_roles;
mod schema;

use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::session::Sessions;
use crate::webauthn::Clock;

pub use schema::{migrations, PLUGIN};

/// The one answer every request gets, known address or not.
pub const NEUTRAL: &str = "If that address has an account, a sign-in link is on its way.";

/// Link lifetime and rate limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// A link dies this long after it was issued.
    pub ttl_ms: i64,
    /// Sliding window the limits count over.
    pub window_ms: i64,
    /// Requests per address hash per window.
    pub per_address: i64,
    /// Requests per IP hash per window.
    pub per_ip: i64,
}

impl Default for Policy {
    /// 15-minute links; 3 per address and 10 per IP per 15 minutes.
    fn default() -> Self {
        Self {
            ttl_ms: 15 * 60 * 1000,
            window_ms: 15 * 60 * 1000,
            per_address: 3,
            per_ip: 10,
        }
    }
}

/// A minted link for a real member. `Debug` never prints the token.
#[derive(Clone)]
pub struct Link {
    pub user: lilith_store::Ulid,
    pub token: String,
    pub expires_ms: i64,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// What a request produced: a link to mail, or nothing. Answer [`NEUTRAL`] either way.
#[derive(Debug, Clone)]
pub struct Requested {
    pub link: Option<Link>,
}

/// Magic-link errors. Redeem failures are all [`Error::Invalid`] on purpose.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("session: {0}")]
    Session(#[from] crate::session::Error),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("too many sign-in link requests; try later")]
    Limited,
    #[error("that is not an email address")]
    BadAddress,
    #[error("this sign-in link is invalid or has expired")]
    Invalid,
}

/// Magic-link result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The magic-link service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Magic {
    clock: Arc<dyn Clock>,
    policy: Policy,
    sessions: Sessions,
}

impl Magic {
    pub fn new(policy: Policy, clock: Arc<dyn Clock>, sessions: Sessions) -> Self {
        Self {
            clock,
            policy,
            sessions,
        }
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// Tagged SHA-256 (domain-separated per use).
pub(crate) fn tagged(tag: &[u8], v: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(tag);
    h.update(v.as_bytes());
    h.finalize().to_vec()
}
