//! Dantalion errors: store failures, refused input and source failures.

/// Why a Dantalion call failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] lilith_store::Error),
    /// Input refused before anything was written (bad community name, bad since).
    #[error("invalid: {0}")]
    Invalid(String),
    /// A watch names a source the host did not register.
    #[error("unknown source {0}")]
    UnknownSource(String),
    /// A source adapter failed (network, parse, missing file); the text is the adapter's.
    #[error("source {id}: {msg}")]
    Source { id: String, msg: String },
    /// Over a staging cap (backlog or rate, review G1): retry later (429).
    #[error("busy: {0}")]
    Busy(String),
}

pub type Result<T> = std::result::Result<T, Error>;
