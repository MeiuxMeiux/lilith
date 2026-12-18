//! Typed Hecate refusals. None carries a passphrase.

/// Hecate errors.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("key derivation: {0}")]
    Kdf(String),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("the passphrase fallback is switched off on this site")]
    Disabled,
    #[error("fresh step-up required")]
    StepUp,
    #[error("passphrase too short: at least {0} characters")]
    TooShort(usize),
    #[error("passphrase too long")]
    TooLong,
    #[error("wrong passphrase")]
    BadPassphrase,
    #[error("too many wrong tries: locked for now")]
    Locked,
    #[error("refused: this is the last way in (add a passkey first)")]
    LastWayIn,
}

/// Hecate result alias.
pub type Result<T> = std::result::Result<T, Error>;

impl From<crate::setup::Error> for Error {
    fn from(e: crate::setup::Error) -> Self {
        match e {
            crate::setup::Error::Store(s) => Error::Store(s),
            crate::setup::Error::Random(r) => Error::Random(r),
            other => Error::Kdf(other.to_string()),
        }
    }
}
