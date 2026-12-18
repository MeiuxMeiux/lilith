//! Caps: append-only rows, latest wins. Lowering is public; raising needs [`OwnerStepUp`].

use lilith_auth::session::Session;
use lilith_store::Conn;

use crate::clock::Period;
use crate::ledger::StoreLedger;
use crate::{prove, sql_int, BudgetError, CapAudit, CapChange, OwnerStepUp, Result};

/// The effective cap for (scope, period). A missing month cap is $0; a missing day cap
/// is `None` (no extra limit).
pub(crate) fn cap_for(t: &Conn<'_>, scope: &str, p: Period) -> lilith_store::Result<Option<u64>> {
    let q = "SELECT cap_micros FROM ledger_caps WHERE scope = ?1 AND period = ?2
             ORDER BY seq DESC LIMIT 1";
    let row = t.opt::<(i64,)>(q, (scope, p.as_str()))?;
    Ok(match (row, p) {
        (Some((v,)), _) => Some(u64::try_from(v).unwrap_or(0)),
        (None, Period::Month) => Some(0),
        (None, Period::Day) => None,
    })
}

/// Held + committed micros for `scope` in one window (`window` from [`Period::key`]).
pub(crate) fn spent_in(
    t: &Conn<'_>,
    scope: &str,
    p: Period,
    window: &str,
) -> lilith_store::Result<u64> {
    let q = match p {
        Period::Day => {
            "SELECT COALESCE(SUM(micros), 0) FROM ledger_entries
             WHERE scope = ?1 AND day = ?2 AND status IN ('held', 'committed')"
        }
        Period::Month => {
            "SELECT COALESCE(SUM(micros), 0) FROM ledger_entries
             WHERE scope = ?1 AND month = ?2 AND status IN ('held', 'committed')"
        }
    };
    let (v,) = t.one::<(i64,)>(q, (scope, window))?;
    Ok(u64::try_from(v).unwrap_or(0))
}

impl StoreLedger {
    /// The effective cap now (see [`cap_for`]).
    pub fn cap(&self, scope: &str, p: Period) -> Result<Option<u64>> {
        Ok(self.store.read(|t| cap_for(t, scope, p))?)
    }

    /// Held + committed micros for `scope` in the current window of `p`.
    pub fn spent(&self, scope: &str, p: Period) -> Result<u64> {
        let window = p.key(self.clock.now_ms());
        Ok(self.store.read(|t| spent_in(t, scope, p, &window))?)
    }

    /// Lower a cap (never raise). Anyone allowed to manage spend may do this; an ask
    /// above the current cap is [`BudgetError::RaiseRefused`]. A missing day cap counts
    /// as unlimited, so setting a first day cap is a lowering. Audited via `audit`.
    pub fn lower_cap(
        &self,
        scope: &str,
        p: Period,
        micros: u64,
        by: &str,
        audit: &dyn CapAudit,
    ) -> Result<()> {
        self.write_cap(scope, p, micros, by, audit, false)
    }

    /// Build the owner proof from an auth session: live owner role + fresh step-up,
    /// else [`BudgetError::NotOwner`] or [`BudgetError::StepUpRequired`].
    pub fn owner_step_up(&self, s: &Session) -> Result<OwnerStepUp> {
        self.store.read(|c| Ok(prove(c, s)))?
    }

    /// Owner-only: set any cap, raising included (a new append-only row). The proof's
    /// owner is the recorded actor. Audited via `audit` in the same transaction.
    pub fn owner_set_cap(
        &self,
        proof: &OwnerStepUp,
        scope: &str,
        p: Period,
        micros: u64,
        audit: &dyn CapAudit,
    ) -> Result<()> {
        let by = proof.user().to_string();
        self.write_cap(scope, p, micros, &by, audit, true)
    }

    /// Unchecked set for this crate's tests and fixtures only.
    #[cfg(test)]
    pub(crate) fn set_cap_unchecked(&self, scope: &str, p: Period, v: u64, by: &str) -> Result<()> {
        self.write_cap(scope, p, v, by, &crate::NoAudit, true)
    }

    fn write_cap(
        &self,
        scope: &str,
        p: Period,
        micros: u64,
        by: &str,
        audit: &dyn CapAudit,
        may_raise: bool,
    ) -> Result<()> {
        let v = sql_int(micros)?;
        let now = sql_int(self.clock.now_ms())?;
        self.store.write(|t| {
            let old = cap_for(t, scope, p)?;
            if let Some(cur) = old.filter(|cur| !may_raise && micros > *cur) {
                return Ok(Err(BudgetError::RaiseRefused {
                    scope: scope.into(),
                    current: cur,
                    asked: micros,
                }));
            }
            let ch = CapChange {
                scope,
                period: p.as_str(),
                old,
                new: micros,
                actor: by,
            };
            audit.record(t, &ch)?;
            insert_cap(t, scope, p, v, now, by)?;
            Ok(Ok(()))
        })?
    }
}

fn insert_cap(
    t: &Conn<'_>,
    scope: &str,
    p: Period,
    v: i64,
    now: i64,
    by: &str,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (scope, p.as_str(), v, now, by),
    )?;
    Ok(())
}
