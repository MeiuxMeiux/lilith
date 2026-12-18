//! Typed setup, invite and recovery refusals.

use crate::rbac;

/// Setup errors. Every refusal is typed; none carries a token or code.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("rbac: {0}")]
    Rbac(#[from] rbac::Error),
    #[error("passkey: {0}")]
    Passkey(#[from] crate::webauthn::Error),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("setup refused: an owner already exists")]
    OwnerExists,
    #[error("recovery refused: no owner yet (use the setup link)")]
    NoOwner,
    #[error("unknown link or invite")]
    Unknown,
    #[error("link or invite already used")]
    Used,
    #[error("link or invite expired")]
    Expired,
    #[error("registration challenge does not belong to this link or invite")]
    NotYourCeremony,
    #[error("an invite cannot grant the owner role")]
    OwnerInvite,
    #[error("invite lifetime must be 1 minute to 30 days")]
    BadTtl,
    #[error("bad display name: 1 to 128 characters, no control characters")]
    BadName,
    #[error("fresh step-up required")]
    StepUp,
    #[error("invalid or used recovery code")]
    BadCode,
    #[error("owner invites: at most 3 per day")]
    OwnerInviteCap,
    #[error("an owner removal is already pending for this user")]
    RemovalPending,
    #[error("the owner removal is not due yet")]
    RemovalNotDue,
    #[error("key derivation: {0}")]
    Kdf(String),
}

/// Setup result alias.
pub type Result<T> = std::result::Result<T, Error>;
