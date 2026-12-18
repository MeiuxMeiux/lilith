//! Price before run (card G9-02): every paid request is quoted, reserved against the
//! host spend ledger, then committed on success or released on failure. An identical
//! request (sha256 of kind, provider, model, prompt and params) is served from
//! `genart_results` at $0 without reserving or sending.
//!
//! - [`Spend`] is the host's K1-08 ledger (`lilith-ledger` `StoreLedger`) seen from the
//!   plugin: caps per day and month on one scope, a missing month cap is $0.
//! - Scope: [`art_scope`] (`<product>.art`), the scope the admin budget panel lists.
//! - A refusal carries a plain hint that says how an owner raises the cap. Nothing here
//!   raises a cap: the plugin can only read the refusal.
//! - The commit is the estimate (an upper bound): providers do not report usage yet.

mod key;
mod quote;
mod run;

pub use key::{image_key, text_key};
pub use quote::{quote_image, quote_text, Plan};
pub use run::{image, text};

use crate::providers::GenError;

/// Budget scope for a product's generated art and copy (`nocturne` -> `nocturne.art`).
pub fn art_scope(product: &str) -> String {
    format!("{product}.art")
}

/// The ledger refused: `asked` would pass `cap` for `period` (`day` or `month`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapHit {
    pub scope: String,
    pub period: &'static str,
    pub cap_micros: u64,
    pub spent_micros: u64,
    pub asked_micros: u64,
}

/// Why the ledger did not grant, commit or release.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpendError {
    #[error("{} cap reached", .0.scope)]
    Cap(CapHit),
    #[error("ledger: {0}")]
    Ledger(String),
}

/// The host spend ledger, as the plugin sees it. Ids are opaque.
pub trait Spend: std::fmt::Debug {
    /// Would `micros` fit every cap of `scope` right now? Holds nothing.
    fn check(&self, scope: &str, micros: u64) -> Result<(), SpendError>;
    /// Hold `micros` on `scope` for one call to `provider`, or refuse.
    fn reserve(&self, scope: &str, provider: &str, micros: u64) -> Result<String, SpendError>;
    /// Close a hold with the actual cost (never above the hold).
    fn commit(&self, id: &str, actual_micros: u64) -> Result<(), SpendError>;
    /// Close a hold at $0 (the call failed or never left).
    fn release(&self, id: &str) -> Result<(), SpendError>;
}

/// Why a budgeted request produced nothing.
#[derive(Debug, thiserror::Error)]
pub enum BudgetError {
    /// Over a cap: nothing was sent or charged. Display is the user-facing hint.
    #[error("{}", hint(.0))]
    Capped(CapHit),
    #[error(transparent)]
    Gen(#[from] GenError),
    #[error("ledger: {0}")]
    Ledger(String),
    #[error("stored result: {0}")]
    Stored(String),
}

impl From<SpendError> for BudgetError {
    fn from(e: SpendError) -> Self {
        match e {
            SpendError::Cap(c) => Self::Capped(c),
            SpendError::Ledger(s) => Self::Ledger(s),
        }
    }
}

fn usd(micros: u64) -> String {
    format!(
        "${}.{:02}",
        micros / 1_000_000,
        (micros % 1_000_000).div_ceil(10_000)
    )
}

/// What the generate button shows when a cap refuses. Says how to raise it; never does.
pub fn hint(c: &CapHit) -> String {
    let why = if c.cap_micros == 0 {
        format!(
            "Generation is capped at $0 ({} {} cap), so this request (about {}) was not sent.",
            c.scope,
            c.period,
            usd(c.asked_micros)
        )
    } else {
        format!(
            "This request (about {}) would pass the {} {} cap of {} ({} already used), so it was not sent.",
            usd(c.asked_micros),
            c.scope,
            c.period,
            usd(c.cap_micros),
            usd(c.spent_micros)
        )
    };
    format!(
        "{why} Nothing was charged. To raise it, an owner opens Admin > Budgets and sets a \
         new {} cap for {} (owner role and a passkey step-up within 5 minutes); admins can \
         only lower caps.",
        c.period, c.scope
    )
}

/// A served result and what it cost (`0` when it came from the stored result).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served<T> {
    pub out: T,
    pub cost_micro_usd: u64,
    pub cached: bool,
}

/// What the generate button shows before running: the estimate (0 when a stored
/// result exists) and, if a cap would refuse, the hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub micro_usd: u64,
    pub cached: bool,
    pub refusal: Option<String>,
}
