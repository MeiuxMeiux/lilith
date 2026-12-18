//! A2P wizard errors: each refusal is typed so routes and tests tell them apart.

use lilith_ledger::prices::PriceError;

#[derive(Debug, thiserror::Error)]
pub enum A2pError {
    /// Content rules failed; the codes name each rule ([`crate::a2p_rules`]).
    #[error("rules: {0:?}")]
    Rules(Vec<&'static str>),
    /// The campaign step needs the campaign form.
    #[error("campaign form missing")]
    NoCampaign,
    #[error("no plan with that hash")]
    NoPlan,
    #[error("plan not approved")]
    NotApproved,
    /// Settings, prices or the pinned account changed since the plan was made.
    #[error("plan is stale")]
    Stale,
    /// Brand first; a step already submitted is not submitted again.
    #[error("step {step} not allowed now ({why})")]
    Order {
        step: &'static str,
        why: &'static str,
    },
    /// The step is claimed by another run, or by an earlier one whose outcome was never
    /// recorded: never resubmitted automatically; the operator reconciles.
    #[error("step {0} already claimed (in flight or unreconciled)")]
    InFlight(&'static str),
    /// No unresolved claim older than the stuck threshold for that step and generation.
    #[error("no stuck claim to resolve")]
    NotStuck,
    /// No provider wired by the host.
    #[error("no provider wired")]
    NotWired,
    /// Live (paid) submission without the keeper's token. None can be made here.
    #[error("live submission is keeper-only")]
    KeeperOnly,
    /// The ledger refused the hold on the live cap (a $0 cap refuses every live call).
    #[error("budget: {0}")]
    Budget(String),
    #[error("provider account does not match the pinned account")]
    AccountMismatch,
    #[error("provider: {0}")]
    Provider(String),
    #[error("price: {0}")]
    Price(#[from] PriceError),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

impl From<crate::SmsError> for A2pError {
    fn from(e: crate::SmsError) -> Self {
        match e {
            crate::SmsError::Store(s) => A2pError::Store(s),
            other => A2pError::Invalid(other.to_string()),
        }
    }
}

pub type A2pResult<T> = std::result::Result<T, A2pError>;
