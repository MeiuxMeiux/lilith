//! Outbox -> Postmark (card M8-01).
//!
//! - [`outbox`]: idempotent enqueue (unique key), claim, status updates; never deletes.
//! - [`settings`]: the kill switch, read live before every message.
//! - [`postmark`]: request/response shape. The server token never enters the plugin:
//!   it holds the vault's opaque handle and sends a [`SECRET_REF`] marker that the
//!   host's egress port swaps for the secret inside the vault boundary.
//! - [`drain`]: the `mail.send` job body (rate limit, kill switch, retry, held on $0 cap).
//! - [`headers`]: allowlisted custom headers; `List-Unsubscribe` rebuilt at send (M8-04c).
//! - [`backfill`]: seals legacy plaintext addresses (idempotent, resumable, M8-04c).
//! - [`testmode`]: owner-only switch + allowlist; the drain holds everyone else.
//! - [`from`] / [`answer`]: per-address From, reply-from (threaded) and compose.
//! - [`verify`] / [`forward`]: verified forward targets, forwards as new messages.

pub mod answer;
pub mod backfill;
pub mod drain;
pub mod forward;
pub mod from;
pub mod headers;
mod load;
pub mod outbox;
pub mod postmark;
mod query;
pub mod settings;
pub mod stale;
pub mod testmode;
pub mod verify;

pub use drain::{drain, Drained, Limits};
pub use outbox::{enqueue, Enqueued, Message, Unsub};

/// Capability for the transactional stream (free in the host registry).
pub const CAP_SEND: &str = "mail:send";
/// Capability for the broadcast stream (paid: the ledger's $0 default cap refuses it).
pub const CAP_BROADCAST: &str = "mail:broadcast";
/// Postmark API host, listed under `[egress]` for both capabilities.
pub const HOST: &str = "api.postmarkapp.com";
/// Vault secret name of the Postmark server token.
pub const TOKEN_SECRET: &str = "postmark_server_token";
/// Header value marker: `lilith-secret-ref:<secret name>`, resolved host-side.
pub const SECRET_REF: &str = "lilith-secret-ref:";
/// Attempts before a transient failure becomes `failed`.
pub const MAX_ATTEMPTS: i64 = 3;

/// Postmark message stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Transactional,
    Broadcast,
}

impl Stream {
    /// Value stored in `mail_outbox.stream`.
    pub fn as_str(self) -> &'static str {
        match self {
            Stream::Transactional => "transactional",
            Stream::Broadcast => "broadcast",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "transactional" => Some(Stream::Transactional),
            "broadcast" => Some(Stream::Broadcast),
            _ => None,
        }
    }
    /// Postmark's default stream id.
    pub fn postmark_id(self) -> &'static str {
        match self {
            Stream::Transactional => "outbound",
            Stream::Broadcast => "broadcast",
        }
    }
    /// Egress capability the send is made under.
    pub fn capability(self) -> &'static str {
        match self {
            Stream::Transactional => CAP_SEND,
            Stream::Broadcast => CAP_BROADCAST,
        }
    }
}

/// Outbox row status. Rows only move forward (or back to queued for a retry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Queued,
    Sending,
    Sent,
    Failed,
    /// Refused by policy (budget cap): kept for a human, never retried automatically.
    Held,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Sending => "sending",
            Status::Sent => "sent",
            Status::Failed => "failed",
            Status::Held => "held",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            Status::Queued,
            Status::Sending,
            Status::Sent,
            Status::Failed,
            Status::Held,
        ]
        .into_iter()
        .find(|st| st.as_str() == s)
    }
}
