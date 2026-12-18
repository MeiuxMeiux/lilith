//! Typed device refusals; [`super::http`] maps them to status codes.

use lilith_store::Ulid;

use crate::rbac;

/// Device errors. Every refusal is typed; [`http`] maps them to status codes.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("rbac: {0}")]
    Rbac(#[from] rbac::Error),
    #[error("passkey: {0}")]
    Passkey(#[from] crate::webauthn::Error),
    #[error("session: {0}")]
    Session(#[from] crate::session::Error),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("fresh step-up required")]
    StepUp,
    #[error("the last passkey cannot be removed")]
    LastPasskey,
    #[error("unknown or removed device {0}")]
    UnknownDevice(Ulid),
    #[error("bad label: 1 to 64 characters, no control characters")]
    BadLabel,
    #[error("unknown add link")]
    LinkUnknown,
    #[error("add link already used")]
    LinkUsed,
    #[error("add link is reserved by a ceremony in progress")]
    LinkBusy,
    #[error("add link expired")]
    LinkExpired,
    #[error("add link's minter lost the right or the minting session ended")]
    LinkRevoked,
    #[error("registration challenge does not belong to this add")]
    NotYourCeremony,
    #[error("forbidden: {0}")]
    Forbidden(&'static str),
}

/// Device result alias.
pub type Result<T> = std::result::Result<T, Error>;
