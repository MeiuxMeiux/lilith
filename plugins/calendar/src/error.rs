//! One error type for the calendar plugin; messages are categories, never raw secrets.

/// What went wrong.
#[derive(Debug, thiserror::Error)]
pub enum CalError {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("{0} is not supported by this provider")]
    Unsupported(&'static str),
    #[error("fetch failed: {0}")]
    Fetch(String),
    #[error("seal failed: {0}")]
    Seal(String),
}

pub type Result<T> = std::result::Result<T, CalError>;
