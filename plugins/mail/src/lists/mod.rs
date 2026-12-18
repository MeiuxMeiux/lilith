//! Lists, double opt-in, one-click unsubscribe and consent (card M8-04a).
//!
//! - Emails at rest are only ciphertext from the injected [`Sealer`], plus a keyed
//!   lookup hash ([`Sealer::mac`]) for dedupe. Plaintext lives in memory only.
//! - Subscribe -> `pending` with a random opt-in token (stored as SHA-256, expires);
//!   [`Lists::confirm`] refuses an unknown, expired or used token.
//! - Unsubscribe and export use signed tokens (MAC from the Sealer); they work without a
//!   session, are idempotent and never delete: a status change plus an append-only
//!   `mail_consent` row (time, keyed ip hash, source).
//! - [`Lists::recipients`] = confirmed AND not unsubscribed AND not suppressed (M8-02
//!   suppressions win), each with RFC 8058 `List-Unsubscribe` headers.
//!
//! Routes get no Ctx: the host wires [`crate::Mail::with_lists`] to [`handle`].

pub mod confirm_page;
mod consent;
mod export;
pub mod form;
pub mod host;
mod resend;
mod route;
mod select;
mod signup;
mod subscribe;
pub(crate) mod token;
mod urlform;

use lilith_sdk::caps::CapError;

pub use export::{ConsentEntry, Export};
pub use host::VaultSealer;
pub use route::{handle, mount, Action, Call, Reply, Runner};
pub use select::Recipient;
pub use subscribe::Subscribed;

/// Default opt-in token lifetime: 48 hours.
pub const OPTIN_TTL_MS: i64 = 48 * 3600 * 1000;

/// Seals emails at rest and keys MACs. Injected by the host (vault-backed, M8-04b).
pub trait Sealer: Send + Sync {
    /// Encrypt (fresh nonce each call).
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Decrypt and authenticate; any mismatch is an error.
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String>;
    /// Keyed 32-byte MAC; `domain` separates uses (lookup, tokens, ip hash).
    fn mac(&self, domain: &str, data: &[u8]) -> [u8; 32];
}

/// Why a list call failed.
#[derive(Debug)]
pub enum ListError {
    Cap(CapError),
    Seal(String),
    BadAddress,
    UnknownList,
    /// Unknown token, bad signature, or a token replaced by a newer one.
    BadToken,
    Expired,
    Used,
}

impl From<CapError> for ListError {
    fn from(e: CapError) -> Self {
        Self::Cap(e)
    }
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ListError {}

/// Where a consent action came from (recorded in `mail_consent.source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Form,
    Link,
    OneClick,
    Admin,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Link => "link",
            Self::OneClick => "one_click",
            Self::Admin => "admin",
        }
    }
}

/// The list service. Holds the injected sealer; every call takes the plugin `Ctx`.
pub struct Lists<'s> {
    pub(crate) sealer: &'s dyn Sealer,
    pub(crate) ttl_ms: i64,
    /// Sender of the confirm mail.
    pub(crate) from: String,
    /// Absolute plugin mount URL (`https://<domain>/p/mail`) for confirm links.
    pub(crate) base: String,
}

impl<'s> Lists<'s> {
    pub fn new(sealer: &'s dyn Sealer) -> Self {
        Self {
            sealer,
            ttl_ms: OPTIN_TTL_MS,
            from: String::new(),
            base: String::new(),
        }
    }

    /// Sender and absolute mount URL for the confirm mail a form subscribe queues.
    pub fn with_mail(mut self, from: &str, base: &str) -> Self {
        self.from = from.to_string();
        self.base = base.trim_end_matches('/').to_string();
        self
    }

    /// Override the opt-in token lifetime.
    pub fn with_ttl(mut self, ttl_ms: i64) -> Self {
        self.ttl_ms = ttl_ms;
        self
    }
}

impl std::fmt::Debug for Lists<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lists")
            .field("ttl_ms", &self.ttl_ms)
            .finish()
    }
}
