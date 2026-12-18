//! Closing a hold: settle (spent), release (the work failed; units come back exactly)
//! or expiry (never settled within the TTL). All are status changes; rows stay. A
//! settled hold may be refunded once, as a new `refund` grant.

use lilith_store::{Conn, Ulid};

use crate::credits::Credits;
use crate::{CreditError, Result};

impl Credits {
    /// Mark the hold spent. An expired hold cannot settle (its units went back).
    pub fn settle(&self, id: Ulid) -> Result<()> {
        self.close(id, "settled")
    }

    /// Give the hold back: the work never ran or failed. Balance is restored exactly.
    pub fn release(&self, id: Ulid) -> Result<()> {
        self.close(id, "released")
    }

    /// Refund a settled hold as a new never-expiring `refund` grant (once per hold).
    pub fn refund(&self, id: Ulid) -> Result<()> {
        let now = self.now()?;
        self.store.write(|t| {
            let q = "SELECT holder, status, units FROM credits_holds WHERE id = ?1";
            let Some((holder, status, units)) = t.opt::<(String, String, i64)>(q, [id])? else {
                return Ok(Err(CreditError::UnknownHold(id.to_string())));
            };
            if status != "settled" {
                return Ok(Err(CreditError::Invalid(format!(
                    "hold {id} is {status}; only settled holds refund"
                ))));
            }
            let n = t.execute(
                "INSERT OR IGNORE INTO credits_grants
                 (id, holder, kind, units, day, ref, created_ms, expires_ms)
                 VALUES (?1, ?2, 'refund', ?3, NULL, ?4, ?5, NULL)",
                (Ulid::new(), holder, units, id.to_string(), now),
            )?;
            Ok(if n == 1 {
                Ok(())
            } else {
                Err(CreditError::AlreadyRefunded(id.to_string()))
            })
        })?
    }

    /// Expire every hold past its TTL now; returns how many. Reserve does this too.
    pub fn expire_due(&self) -> Result<usize> {
        let now = self.now()?;
        Ok(self.store.write(|t| sweep(t, now))?)
    }

    fn close(&self, id: Ulid, to: &str) -> Result<()> {
        let now = self.now()?;
        self.store.write(|t| {
            sweep(t, now)?;
            let q = "SELECT status FROM credits_holds WHERE id = ?1";
            let Some((status,)) = t.opt::<(String,)>(q, [id])? else {
                return Ok(Err(CreditError::UnknownHold(id.to_string())));
            };
            if status != "reserved" {
                let id = id.to_string();
                return Ok(Err(CreditError::Closed { id, status }));
            }
            t.execute(
                "UPDATE credits_holds SET status = ?2, settled_ms = ?3 WHERE id = ?1",
                (id, to, now),
            )?;
            Ok(Ok(()))
        })?
    }
}

/// Mark every reserved hold past its expiry as `expired` (a status change, never a delete).
pub(crate) fn sweep(t: &Conn<'_>, now: i64) -> lilith_store::Result<usize> {
    t.execute(
        "UPDATE credits_holds SET status = 'expired', settled_ms = ?1
         WHERE status = 'reserved' AND expires_ms <= ?1",
        [now],
    )
}
