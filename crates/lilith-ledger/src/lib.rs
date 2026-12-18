//! lilith-ledger: cost, usage and budgets (card K1-08). Paid things default to a $0 cap.
//!
//! - Money is integer micro-dollars (1 USD = 1_000_000); usage is integer units.
//! - [`StoreLedger::reserve`] prices a call before it runs: inside one `BEGIN IMMEDIATE`
//!   transaction it sweeps expired holds, sums held + committed spend for the scope's
//!   current UTC day and month, and refuses with [`BudgetError::CapReached`] if the new
//!   hold would pass a cap. Then [`StoreLedger::commit`] or [`StoreLedger::release`].
//! - Caps: the latest `ledger_caps` row per (scope, period). No month cap row means a
//!   $0 cap, so every paid call is refused; a missing day cap adds no extra limit.
//! - [`StoreLedger::lower_cap`] only lowers. Raising goes through
//!   [`StoreLedger::owner_set_cap`], which demands an [`OwnerStepUp`] proof. The proof is
//!   built only by [`StoreLedger::owner_step_up`] from an auth [`Session`] (itself built
//!   only by lilith-auth): owner role checked live in the database, step-up < 5 minutes.
//!   Every cap change goes through a [`CapAudit`] hook in the same transaction.
//! - Rows are never deleted (triggers enforce it); release and expiry are status changes.
//! - [`StoreLedger`] also implements [`lilith_egress::Ledger`] (egress prices in cents).
//!
//! The proof cannot be forged (private field, no public constructor but the session one):
//! ```compile_fail
//! let p = lilith_ledger::OwnerStepUp { user: lilith_store::Ulid::new(), _seal: () };
//! ```

use lilith_auth::session::Session;
use lilith_store::{Conn, Ulid};

mod caps;
mod clock;
mod egress;
mod ledger;
pub mod prices;
mod schema;
mod settle;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_concurrency;
#[cfg(test)]
mod tests_rows;
pub use clock::{Clock, ManualClock, Period, SystemClock};
pub use ledger::{Charge, Hold, StoreLedger, DEFAULT_TTL_MS};
pub use schema::{install, migrations, PLUGIN};

/// Proof that the caller is an owner (checked live) with a fresh passkey step-up.
/// Only [`StoreLedger::owner_step_up`] makes one; it is not `Clone`, so it lives for
/// one request.
#[derive(Debug)]
pub struct OwnerStepUp {
    user: Ulid,
    _seal: (),
}

impl OwnerStepUp {
    /// The owner this proof was issued for.
    pub fn user(&self) -> Ulid {
        self.user
    }
}

/// One cap change, handed to [`CapAudit`] before the row is written.
#[derive(Debug, Clone, Copy)]
pub struct CapChange<'a> {
    pub scope: &'a str,
    pub period: &'static str,
    /// The effective cap before (`None`: no day cap).
    pub old: Option<u64>,
    pub new: u64,
    pub actor: &'a str,
}

/// Records a cap change on the caller's connection, inside the cap write transaction.
pub trait CapAudit {
    fn record(&self, c: &Conn<'_>, change: &CapChange<'_>) -> lilith_store::Result<()>;
}

#[cfg(test)]
pub(crate) struct NoAudit; // test-only: records nothing

#[cfg(test)]
impl CapAudit for NoAudit {
    fn record(&self, _: &Conn<'_>, _: &CapChange<'_>) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Owner-proof check: the live role of `s.user` must be owner and `s` stepped up.
pub(crate) fn prove(c: &Conn<'_>, s: &Session) -> Result<OwnerStepUp> {
    use lilith_auth::rbac;
    match rbac::role_of(c, s.user) {
        Ok(r) if r == rbac::OWNER => {}
        Ok(_) | Err(rbac::Error::UnknownUser(_) | rbac::Error::Forbidden(_)) => {
            return Err(BudgetError::NotOwner)
        }
        Err(e) => return Err(BudgetError::Auth(e.to_string())),
    }
    if !s.stepped_up() {
        return Err(BudgetError::StepUpRequired);
    }
    Ok(OwnerStepUp {
        user: s.user,
        _seal: (),
    })
}

/// Micro-dollars per cent (egress prices in cents).
pub const MICROS_PER_CENT: u64 = 10_000;

/// Why the ledger refused or failed. Callers match on the variant, not the text.
#[derive(Debug, thiserror::Error)]
pub enum BudgetError {
    #[error(
        "{scope}: {period} cap {cap_micros}u$ reached ({spent_micros} spent, {asked_micros} asked)"
    )]
    CapReached {
        scope: String,
        period: &'static str,
        cap_micros: u64,
        spent_micros: u64,
        asked_micros: u64,
    },
    #[error("{scope}: raising a cap is owner-only ({current} -> {asked} refused)")]
    RaiseRefused {
        scope: String,
        current: u64,
        asked: u64,
    },
    #[error("raising a cap is owner-only")]
    NotOwner,
    #[error("raising a cap needs a fresh passkey step-up")]
    StepUpRequired,
    #[error("auth: {0}")]
    Auth(String),
    #[error("unknown reservation {0}")]
    UnknownReservation(String),
    #[error("reservation {0} is already settled")]
    AlreadySettled(String),
    #[error("commit of {actual} exceeds the {reserved} reserved")]
    OverReservation { reserved: u64, actual: u64 },
    #[error("invalid charge: {0}")]
    Invalid(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Ledger result alias.
pub type Result<T> = std::result::Result<T, BudgetError>;

/// u64 amount to a SQLite integer, refusing values past i64::MAX.
pub(crate) fn sql_int(v: u64) -> Result<i64> {
    i64::try_from(v).map_err(|_| BudgetError::Invalid(format!("{v} is too large")))
}
