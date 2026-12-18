//! Agent token errors.

use super::Scope;

/// Agent token errors. Every refusal is typed; bad credentials are one variant.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("forbidden scope {0}: secrets, passkeys, budgets and roles are never granted")]
    ForbiddenScope(String),
    #[error("unknown scope {0}")]
    UnknownScope(String),
    #[error("at least one scope is required")]
    NoScopes,
    #[error("forbidden: missing permission {0}")]
    Forbidden(String),
    #[error("step-up required")]
    StepUp,
    #[error("bad label: 1 to 64 characters")]
    BadLabel,
    #[error("lifetime out of bounds")]
    BadTtl,
    /// Revoke named an id that does not exist (never returned by `verify`).
    #[error("unknown token")]
    UnknownToken,
    #[error("invalid credentials")]
    Invalid,
    #[error("token revoked")]
    Revoked,
    #[error("token expired")]
    Expired,
    #[error("scope {0:?} not granted")]
    NotGranted(Scope),
    #[error("randomness: {0}")]
    Random(String),
}

/// Agent token result alias.
pub type Result<T> = std::result::Result<T, Error>;
