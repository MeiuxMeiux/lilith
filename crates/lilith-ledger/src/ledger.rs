//! Reserve -> commit/release on lilith-store. One `BEGIN IMMEDIATE` per reserve makes
//! the cap check and the hold atomic, so concurrent reserves never pass a cap.

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};

use crate::caps::{cap_for, spent_in};
use crate::clock::{Clock, Period, SystemClock};
use crate::{sql_int, BudgetError, Result};

/// A hold that was never settled is expired (released) after this long: 15 minutes.
pub const DEFAULT_TTL_MS: u64 = 15 * 60 * 1000;

/// One priced call: who spends, on what, how much. Priced before it runs.
#[derive(Debug, Clone, Copy)]
pub struct Charge<'a> {
    /// Budget scope (a capability or plugin id); caps are looked up by it.
    pub scope: &'a str,
    pub plugin: &'a str,
    pub provider: &'a str,
    pub units: u64,
    pub micros: u64,
}

/// A granted reservation. Settle it with [`StoreLedger::commit`] or [`StoreLedger::release`].
#[must_use = "a hold must be committed or released"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub id: Ulid,
    pub micros: u64,
}

/// The spend ledger on a lilith-store database migrated with [`crate::migrations`].
#[derive(Debug, Clone)]
pub struct StoreLedger {
    pub(crate) store: Store,
    pub(crate) clock: Arc<dyn Clock>,
    ttl_ms: u64,
}

impl StoreLedger {
    /// System clock, default TTL.
    pub fn new(store: Store) -> Self {
        Self::with_clock(store, Arc::new(SystemClock))
    }

    pub fn with_clock(store: Store, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            clock,
            ttl_ms: DEFAULT_TTL_MS,
        }
    }

    /// Override how long an unsettled hold lives.
    pub fn ttl_ms(mut self, ms: u64) -> Self {
        self.ttl_ms = ms.max(1);
        self
    }

    /// Price `c` against every cap of its scope and hold the amount, or refuse.
    pub fn reserve(&self, c: &Charge<'_>) -> Result<Hold> {
        let micros = sql_int(c.micros)?;
        let units = sql_int(c.units)?;
        let now = self.clock.now_ms();
        let (day, month) = (Period::Day.key(now), Period::Month.key(now));
        let expires = sql_int(now.saturating_add(self.ttl_ms))?;
        let now_i = sql_int(now)?;
        self.store.write(|t| {
            sweep(t, now_i)?;
            for p in Period::ALL {
                let window = if p == Period::Day { &day } else { &month };
                let Some(cap) = cap_for(t, c.scope, p)? else {
                    continue;
                };
                let spent = spent_in(t, c.scope, p, window)?;
                if cap == 0 || spent.saturating_add(c.micros) > cap {
                    return Ok(Err(BudgetError::CapReached {
                        scope: c.scope.into(),
                        period: p.as_str(),
                        cap_micros: cap,
                        spent_micros: spent,
                        asked_micros: c.micros,
                    }));
                }
            }
            let id = Ulid::new();
            t.execute(
                "INSERT INTO ledger_entries (id, scope, plugin, provider, units, micros,
                 reserved_micros, day, month, status, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, 'held', ?9, ?10)",
                (
                    id, c.scope, c.plugin, c.provider, units, micros, &day, &month, now_i, expires,
                ),
            )?;
            Ok(Ok(Hold {
                id,
                micros: c.micros,
            }))
        })?
    }
}

/// Mark every hold past its expiry as `expired` (a status change, never a delete).
pub(crate) fn sweep(t: &Conn<'_>, now: i64) -> lilith_store::Result<usize> {
    t.execute(
        "UPDATE ledger_entries SET status = 'expired', micros = 0, settled_ms = ?1
         WHERE status = 'held' AND expires_ms <= ?1",
        [now],
    )
}
