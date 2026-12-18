//! Settling a hold: commit (spent) or release (never ran). Both are status changes.

use lilith_store::{Conn, Ulid};

use crate::ledger::{sweep, StoreLedger};
use crate::{sql_int, BudgetError, Result};

impl StoreLedger {
    /// Record the call as spent at `actual` micros (at most the reserved amount). A hold
    /// that already expired is still committed: real spend is never dropped.
    pub fn commit(&self, id: Ulid, actual: u64) -> Result<()> {
        let now = sql_int(self.clock.now_ms())?;
        let actual_i = sql_int(actual)?;
        self.settle(
            id,
            |t, reserved| {
                if actual > reserved {
                    return Ok(Err(BudgetError::OverReservation { reserved, actual }));
                }
                t.execute(
                    "UPDATE ledger_entries SET status = 'committed', micros = ?2, settled_ms = ?3
                 WHERE id = ?1",
                    (id, actual_i, now),
                )?;
                Ok(Ok(()))
            },
            true,
        )
    }

    /// Give the hold back (the call never ran). The row stays, marked `released`.
    pub fn release(&self, id: Ulid) -> Result<()> {
        let now = sql_int(self.clock.now_ms())?;
        self.settle(
            id,
            |t, _| {
                t.execute(
                    "UPDATE ledger_entries SET status = 'released', micros = 0, settled_ms = ?2
                 WHERE id = ?1",
                    (id, now),
                )?;
                Ok(Ok(()))
            },
            false,
        )
    }

    /// Expire every hold past its TTL now; returns how many. Reserve also does this.
    pub fn expire_due(&self) -> Result<usize> {
        let now = sql_int(self.clock.now_ms())?;
        Ok(self.store.write(|t| sweep(t, now))?)
    }

    /// Load the hold's status and reserved amount, then run `f` if it may settle.
    fn settle(
        &self,
        id: Ulid,
        f: impl FnOnce(&Conn<'_>, u64) -> lilith_store::Result<Result<()>>,
        late_ok: bool,
    ) -> Result<()> {
        self.store.write(|t| {
            let q = "SELECT status, reserved_micros FROM ledger_entries WHERE id = ?1";
            let Some((status, reserved)) = t.opt::<(String, i64)>(q, [id])? else {
                return Ok(Err(BudgetError::UnknownReservation(id.to_string())));
            };
            if status != "held" && !(late_ok && status == "expired") {
                return Ok(Err(BudgetError::AlreadySettled(id.to_string())));
            }
            f(t, u64::try_from(reserved).unwrap_or(0))
        })?
    }
}
