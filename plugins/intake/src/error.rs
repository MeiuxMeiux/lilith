//! Why intake refused or failed. Callers match on the variant, not the text. A refusal
//! never changes anything: it is decided before any row is written.

use lilith_pricing::PricingError;

/// Intake error.
#[derive(Debug, thiserror::Error)]
pub enum IntakeError {
    #[error("illegal: {action} from {from}")]
    Illegal {
        from: &'static str,
        action: &'static str,
    },
    #[error("unknown inquiry {0}")]
    Unknown(String),
    #[error("inquiry has no quote")]
    NoQuote,
    #[error("quote expired at {expired_ms}")]
    QuoteExpired { expired_ms: i64 },
    #[error("{date} is a blocked date")]
    Blocked { date: String },
    #[error("slot is outside working hours")]
    OutsideHours,
    #[error("slot starts before the lead time (earliest {earliest_ms})")]
    TooSoon { earliest_ms: i64 },
    #[error("shorter than the shortest booking ({min_ms} ms)")]
    TooShort { min_ms: i64 },
    #[error("{date} already has {max} bookings")]
    DayFull { date: String, max: u32 },
    #[error("slot overlaps a booking")]
    Taken,
    #[error("starts after the booking horizon (latest {latest_ms})")]
    TooFar { latest_ms: i64 },
    #[error("already {max} open requests for this address")]
    TooManyOpen { max: i64 },
    #[error("too many requests from this address, try later")]
    EmailLimited,
    #[error("requests are switched off")]
    RequestsOff,
    #[error("pricing: {0}")]
    Pricing(#[from] PricingError),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Intake result alias.
pub type Result<T> = std::result::Result<T, IntakeError>;
