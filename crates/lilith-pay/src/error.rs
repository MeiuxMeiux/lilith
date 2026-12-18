//! Typed errors with stable code strings. Never fake success.
use std::fmt;

/// Stable error codes. Add, never rename: callers and UIs match on these.
pub mod codes {
    pub const UNCONFIGURED: &str = "pay.unconfigured";
    pub const DISABLED: &str = "pay.disabled";
    pub const UNSUPPORTED: &str = "pay.unsupported";
    pub const NO_ROUTE: &str = "pay.no_route";
    pub const ILLEGAL: &str = "pay.illegal";
    pub const CURRENCY_MISMATCH: &str = "pay.currency_mismatch";
    pub const OVER_CAPTURE: &str = "pay.over_capture";
    pub const OVER_REFUND: &str = "pay.over_refund";
    pub const INVALID_AMOUNT: &str = "pay.invalid_amount";
    pub const INVALID_CURRENCY: &str = "pay.invalid_currency";
    pub const NOT_FOUND: &str = "pay.not_found";
    pub const LEDGER: &str = "pay.ledger";

    /// Every code, for tests and docs.
    pub const ALL: &[&str] = &[
        UNCONFIGURED,
        DISABLED,
        UNSUPPORTED,
        NO_ROUTE,
        ILLEGAL,
        CURRENCY_MISMATCH,
        OVER_CAPTURE,
        OVER_REFUND,
        INVALID_AMOUNT,
        INVALID_CURRENCY,
        NOT_FOUND,
        LEDGER,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayError {
    pub code: &'static str,
    pub detail: String,
}

impl PayError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        PayError {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PayError {}
