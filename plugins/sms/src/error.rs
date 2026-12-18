//! One error type; refusals are typed so callers (and tests) can tell them apart.

use crate::sig::SigRefusal;
use crate::State;

/// Why an outbound send was refused before (or instead of) reaching a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The provider state is not `ok`.
    NotOk(State),
    OptedOut,
    QuietHours,
    DayCap,
    /// The ledger refused the reserve (a $0 cap refuses every send).
    Budget(String),
}

impl Refusal {
    /// Value stored in `sms_outbox.reason`.
    pub fn code(&self) -> String {
        match self {
            Refusal::NotOk(s) => format!("state.{}", s.as_str()),
            Refusal::OptedOut => "opted_out".into(),
            Refusal::QuietHours => "quiet_hours".into(),
            Refusal::DayCap => "day_cap".into(),
            Refusal::Budget(_) => "budget".into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Budget(why) => write!(f, "budget: {why}"),
            other => f.write_str(&other.code()),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SmsError {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("send refused: {0}")]
    Refused(Refusal),
    #[error("webhook refused: {0:?}")]
    Signature(SigRefusal),
    #[error("provider account does not match the pinned account")]
    AccountMismatch,
    #[error("provider: {0}")]
    Provider(String),
    #[error("message {0} is already sending")]
    InFlight(i64),
    #[error("invalid: {0}")]
    Invalid(String),
    /// Sealing, opening or keying a number failed (wrong key, tampered blob, no vault).
    #[error("sealer: {0}")]
    Seal(String),
}

pub type Result<T> = std::result::Result<T, SmsError>;

/// Milliseconds as a SQL integer.
pub(crate) fn sql_int(v: u64) -> Result<i64> {
    i64::try_from(v).map_err(|_| SmsError::Invalid(format!("{v} out of range")))
}
