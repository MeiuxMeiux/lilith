//! Typed errors with stable code strings.
use std::fmt;

/// Stable error codes. Append only: callers and UIs match on these.
pub mod codes {
    pub const DECODE: &str = "pricing.decode";
    pub const VERSION: &str = "pricing.version";
    pub const NEGATIVE: &str = "pricing.negative";
    pub const DUPLICATE: &str = "pricing.duplicate";
    pub const UNKNOWN_SKU: &str = "pricing.unknown_sku";
    pub const UNKNOWN_KNOB: &str = "pricing.unknown_knob";
    pub const BAD_BPS: &str = "pricing.bad_bps";
    pub const BAD_COMBO: &str = "pricing.bad_combo";
    pub const QTY: &str = "pricing.qty";
    pub const UNKNOWN_COUPON: &str = "pricing.unknown_coupon";
    pub const UNKNOWN_GROUP: &str = "pricing.unknown_group";
    pub const GROUP_CONFLICT: &str = "pricing.group_conflict";
    pub const OVERFLOW: &str = "pricing.overflow";
    pub const TOO_MANY_LINES: &str = "pricing.too_many_lines";
    pub const INVARIANT: &str = "pricing.invariant";

    /// Every code, for tests and docs.
    pub const ALL: &[&str] = &[
        DECODE,
        VERSION,
        NEGATIVE,
        DUPLICATE,
        UNKNOWN_SKU,
        UNKNOWN_KNOB,
        BAD_BPS,
        BAD_COMBO,
        QTY,
        UNKNOWN_COUPON,
        UNKNOWN_GROUP,
        GROUP_CONFLICT,
        OVERFLOW,
        TOO_MANY_LINES,
        INVARIANT,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PricingError {
    pub code: &'static str,
    pub detail: String,
}

impl PricingError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        PricingError {
            code,
            detail: detail.into(),
        }
    }

    pub(crate) fn overflow(what: &str) -> Self {
        PricingError::new(codes::OVERFLOW, format!("{what} overflows i64 cents"))
    }
}

impl fmt::Display for PricingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PricingError {}

pub type Result<T> = std::result::Result<T, PricingError>;

/// Checked i64 add that maps overflow to `pricing.overflow`.
pub(crate) fn add(a: i64, b: i64, what: &str) -> Result<i64> {
    a.checked_add(b).ok_or_else(|| PricingError::overflow(what))
}

/// Checked i64 multiply that maps overflow to `pricing.overflow`.
pub(crate) fn mul(a: i64, b: i64, what: &str) -> Result<i64> {
    a.checked_mul(b).ok_or_else(|| PricingError::overflow(what))
}
