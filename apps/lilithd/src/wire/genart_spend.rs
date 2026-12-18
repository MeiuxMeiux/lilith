//! G9-SPEND-ADAPTER: genart's budget [`Spend`] over the host ledger ([`StoreLedger`]).
//! The four calls map 1:1: `check` reads cap and spent (holds nothing), `reserve` is the
//! ledger's atomic cap-check-and-hold, `commit`/`release` settle by hold id. A missing
//! month cap is $0 (the ledger's rule), so an unset `<product>.art` refuses with genart's
//! raise hint. Nothing here creates or raises a cap.

use std::sync::Arc;

use genart::budget::{CapHit, Spend, SpendError};
use lilith_ledger::{BudgetError, Charge, Period, StoreLedger};
use lilith_store::Ulid;

/// Plugin id written on every ledger row this adapter holds.
pub const PLUGIN: &str = "genart";

/// [`Spend`] for genart, backed by the boot ledger.
#[derive(Debug, Clone)]
pub struct LedgerSpend(Arc<StoreLedger>);

impl LedgerSpend {
    pub fn new(ledger: Arc<StoreLedger>) -> Self {
        Self(ledger)
    }
}

fn err(e: BudgetError) -> SpendError {
    match e {
        BudgetError::CapReached {
            scope,
            period,
            cap_micros,
            spent_micros,
            asked_micros,
        } => SpendError::Cap(CapHit {
            scope,
            period,
            cap_micros,
            spent_micros,
            asked_micros,
        }),
        other => SpendError::Ledger(other.to_string()),
    }
}

fn id(s: &str) -> Result<Ulid, SpendError> {
    s.parse::<Ulid>()
        .map_err(|_| SpendError::Ledger(format!("unknown reservation {s}")))
}

impl Spend for LedgerSpend {
    fn check(&self, scope: &str, micros: u64) -> Result<(), SpendError> {
        for p in [Period::Day, Period::Month] {
            let Some(cap) = self.0.cap(scope, p).map_err(err)? else {
                continue;
            };
            let spent = self.0.spent(scope, p).map_err(err)?;
            if cap == 0 || spent.saturating_add(micros) > cap {
                return Err(SpendError::Cap(CapHit {
                    scope: scope.into(),
                    period: p.as_str(),
                    cap_micros: cap,
                    spent_micros: spent,
                    asked_micros: micros,
                }));
            }
        }
        Ok(())
    }

    fn reserve(&self, scope: &str, provider: &str, micros: u64) -> Result<String, SpendError> {
        let charge = Charge {
            scope,
            plugin: PLUGIN,
            provider,
            units: 1,
            micros,
        };
        let hold = self.0.reserve(&charge).map_err(err)?;
        Ok(hold.id.to_string())
    }

    fn commit(&self, hold: &str, actual_micros: u64) -> Result<(), SpendError> {
        self.0.commit(id(hold)?, actual_micros).map_err(err)
    }

    fn release(&self, hold: &str) -> Result<(), SpendError> {
        self.0.release(id(hold)?).map_err(err)
    }
}
