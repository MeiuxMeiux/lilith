//! Why commerce refused or failed. Callers match on the variant, not the text.

/// Commerce error. Refusals never change anything already stored.
#[derive(Debug, thiserror::Error)]
pub enum CommerceError {
    #[error("unknown {kind} {id}")]
    Unknown { kind: &'static str, id: String },
    #[error("{0} already exists")]
    Duplicate(String),
    #[error("{0} is not sellable (inactive, or no active variant)")]
    NotSellable(String),
    #[error("insufficient stock for {variant}: {available} available, {asked} asked")]
    Insufficient {
        variant: String,
        available: i64,
        asked: i64,
    },
    #[error("illegal order transition: {from} --{action}--> (not in TRANSITIONS)")]
    Illegal {
        from: &'static str,
        action: &'static str,
    },
    #[error("{action} needs payment {needs}, payment is {have}")]
    PaymentGuard {
        action: &'static str,
        needs: &'static str,
        have: &'static str,
    },
    #[error("payment: {0}")]
    Pay(#[from] lilith_pay::PayError),
    #[error("blocked by purchase rules: {0:?}")]
    Blocked(Vec<&'static str>),
    #[error("reservation {id} is already {status}")]
    Closed { id: String, status: String },
    /// Unknown, not started, expired or used up: one neutral refusal, by design.
    #[error("{}", codes::COUPON_INVALID)]
    CouponInvalid,
    #[error("fulfilment driver {0} is not configured")]
    Unconfigured(String),
    #[error("cart is over {max} lines")]
    TooManyLines { max: usize },
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Stable refusal codes commerce adds (rule blockers keep `lilith_pay::rules::codes`).
pub mod codes {
    pub const COUPON_INVALID: &str = "commerce.coupon.invalid";
}

/// Commerce result alias.
pub type Result<T> = std::result::Result<T, CommerceError>;

pub(crate) fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(CommerceError::Invalid(msg.into()))
}

/// A quantity that must be at least 1, as a SQLite integer.
pub(crate) fn qty(q: u32) -> Result<i64> {
    if q == 0 {
        return invalid("qty must be at least 1");
    }
    Ok(i64::from(q))
}

/// Milliseconds as a SQLite integer.
pub(crate) fn ms(v: u64) -> Result<i64> {
    i64::try_from(v).or_else(|_| invalid(format!("{v} ms is too large")))
}

/// Store result whose inner value is a refusal: refusals roll back nothing but return.
pub(crate) type Tx<T> = lilith_store::Result<Result<T>>;

/// Inside a `Tx` closure: unwrap a value, or return its refusal as `Ok(Err(..))`.
macro_rules! refuse {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return Ok(Err(e.into())),
        }
    };
}
pub(crate) use refuse;
