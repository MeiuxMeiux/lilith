//! Setup wizard errors: every refusal is typed so routes and tests tell them apart.

use lilith_ledger::prices::PriceError;

#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    /// A live provider is never driven without a keeper token (none can be made here).
    #[error("live registration is keeper-only")]
    KeeperOnly,
    #[error("step {0} has no approval")]
    NoApproval(&'static str),
    /// The approval names another step or an older plan (the plan changed).
    #[error("approval does not match the current plan for {0}")]
    StaleApproval(&'static str),
    /// Steps apply in order; this one is not next.
    #[error("step {step} is not next (next: {next})")]
    OutOfOrder {
        step: &'static str,
        next: &'static str,
    },
    /// The ledger refused the reserve (a $0 cap refuses every paid step).
    #[error("budget: {0}")]
    Budget(String),
    #[error("price: {0}")]
    Price(#[from] PriceError),
    #[error("provider account does not match the pinned account")]
    AccountMismatch,
    #[error("provider: {0}")]
    Provider(String),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

impl From<crate::SmsError> for SetupError {
    fn from(e: crate::SmsError) -> Self {
        match e {
            crate::SmsError::Store(s) => SetupError::Store(s),
            other => SetupError::Invalid(other.to_string()),
        }
    }
}

pub type SetupResult<T> = std::result::Result<T, SetupError>;
