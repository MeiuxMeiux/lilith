//! Typed member refusals.

use crate::rbac;

/// Member errors. Every refusal is typed; none carries an email or other PII.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("rbac: {0}")]
    Rbac(#[from] rbac::Error),
    #[error("passkey: {0}")]
    Passkey(#[from] crate::webauthn::Error),
    #[error("public sign-up is off")]
    SignupsClosed,
    #[error("bad handle: {0}")]
    BadHandle(&'static str),
    #[error("handle is reserved")]
    Reserved,
    #[error("handle is taken (or looks like one that is)")]
    HandleTaken,
    #[error("bad display name: 1 to 64 characters, no control characters")]
    BadName,
    #[error("bad email address")]
    BadEmail,
    #[error("bad bio: plain text, up to 500 characters")]
    BadBio,
    #[error("bad avatar key: a storage key reference only")]
    BadAvatar,
    #[error("registration challenge does not belong to a sign-up")]
    NotYourCeremony,
    #[error("not a member account")]
    NotMember,
    #[error("unknown member")]
    Unknown,
    #[error("member is not deleted")]
    NotDeleted,
    #[error("fresh step-up required")]
    StepUp,
}

/// Member result alias.
pub type Result<T> = std::result::Result<T, Error>;
