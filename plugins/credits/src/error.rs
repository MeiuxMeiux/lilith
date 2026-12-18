//! Why credits refused or failed. Callers match on the variant, not the text.

/// Credits error. Refusals (`Insufficient`, `CapReached`, `NotEntitled`) never change
/// anything the holder already has; they only stop a new reserve.
#[derive(Debug, thiserror::Error)]
pub enum CreditError {
    #[error("insufficient credits: {have} available, {asked} asked")]
    Insufficient { have: u64, asked: u64 },
    #[error("{scope} day cap {cap} reached ({used} used, {asked} asked)")]
    CapReached {
        /// `member`, `guest` or `global`.
        scope: &'static str,
        cap: u64,
        used: u64,
        asked: u64,
    },
    #[error("no live entitlement for {0}")]
    NotEntitled(String),
    #[error("unknown hold {0}")]
    UnknownHold(String),
    #[error("hold {id} is already {status}")]
    Closed { id: String, status: String },
    #[error("hold {0} was already refunded")]
    AlreadyRefunded(String),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Credits result alias.
pub type Result<T> = std::result::Result<T, CreditError>;

/// u64 amount to a SQLite integer, refusing values past i64::MAX.
pub(crate) fn sql_int(v: u64) -> Result<i64> {
    i64::try_from(v).map_err(|_| CreditError::Invalid(format!("{v} is too large")))
}

/// A stored (non-negative) integer back to u64.
pub(crate) fn unsigned(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

/// A unit count that must be at least 1, as a SQLite integer.
pub(crate) fn positive(units: u64) -> Result<i64> {
    if units == 0 {
        return Err(CreditError::Invalid("units must be at least 1".into()));
    }
    sql_int(units)
}
