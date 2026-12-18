//! The one contract every chat platform implements. A platform = one [`Adapter`]; the
//! outbox only sees [`Outbound`], [`Receipt`] and [`SendError`]. Nothing above this
//! module knows what a given platform is.

use serde::{Deserialize, Serialize};

/// What a platform can do, so a reply degrades cleanly ([`crate::render`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caps {
    /// Can send images and files.
    pub attachments: bool,
    /// Native reply buttons; otherwise choices become a numbered list.
    pub buttons: bool,
    /// Can post in group chats.
    pub groups: bool,
    /// May message a person who has not written first.
    pub initiate_dm: bool,
    /// Renders simple `*bold*` and `` `code` ``; otherwise markers are stripped.
    pub markup: bool,
    /// Hard limit per message in characters; 0 = none known.
    pub max_text: usize,
}

/// A person or group on one platform. `id` is personal data: sealed at rest, never logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub group: bool,
}

/// A file by media key; the adapter fetches or uploads the bytes itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub media_key: String,
    pub mime: String,
}

/// One message for the platform to deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbound {
    pub to: Peer,
    pub text: String,
    pub attachments: Vec<Attachment>,
    /// Quick replies (only when the platform has buttons).
    pub buttons: Vec<String>,
    /// `<outbox row id>:<part>`: a retry with the same key must not double-send.
    pub idem_key: String,
}

/// What the platform returned for a delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub external_id: String,
}

/// Adapter state for diagnostics. `detail` never holds a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ok,
    Degraded,
    Down,
    /// Switched off or not set up: the outbox holds its rows.
    Off,
}

/// Platform failures, mapped so the outbox can decide: retry, hold or fail.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error("rate limited, retry later")]
    RateLimited,
    #[error("recipient unreachable or has blocked us")]
    Blocked,
    #[error("platform rules forbid this send")]
    NotAllowed,
    #[error("adapter is switched off")]
    Off,
    #[error("platform window closed, only templates may go out")]
    WindowClosed,
    #[error("spending cap reached, paid sends are held")]
    Capped,
    #[error("transient: {0}")]
    Transient(String),
}

/// The plugin contract. Only the outbox worker calls [`Adapter::transmit`]
/// (scripts/cerberus.sh fails the build on any other call site).
pub trait Adapter: Send + Sync {
    /// Platform name, e.g. "loopback"; matches the outbox row's `channel`.
    fn kind(&self) -> &str;
    fn caps(&self) -> Caps;
    /// Deliver one message. Must be safe from many threads and idempotent per `idem_key`.
    fn transmit(&self, m: &Outbound) -> Result<Receipt, SendError>;
    fn health(&self) -> Health;
}
