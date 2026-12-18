//! [`lilith_egress::Ledger`] for [`StoreLedger`]. Egress prices a capability in cents;
//! the ledger stores micro-dollars. The capability name is the budget scope and the
//! provider; its first dotted segment is the plugin (`nocturne.mail` -> `nocturne`).

use lilith_egress::{Ledger, LedgerRefusal, Reservation};
use lilith_store::Ulid;

use crate::{Charge, StoreLedger, MICROS_PER_CENT};

impl Ledger for StoreLedger {
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let micros = cents
            .checked_mul(MICROS_PER_CENT)
            .ok_or_else(|| LedgerRefusal(format!("{capability}: {cents}c overflows")))?;
        let plugin = capability.split('.').next().unwrap_or(capability);
        let charge = Charge {
            scope: capability,
            plugin,
            provider: capability,
            units: 1,
            micros,
        };
        let hold = StoreLedger::reserve(self, &charge).map_err(|e| LedgerRefusal(e.to_string()))?;
        Ok(Reservation {
            id: hold.id.to_string(),
            cents,
        })
    }

    /// `sent` commits the full reserved price; not sent releases it. Errors cannot be
    /// returned through the trait, so they are reported on stderr (an unsettled hold
    /// still expires after its TTL).
    fn settle(&self, r: Reservation, sent: bool) {
        let out =
            r.id.parse::<Ulid>()
                .map_err(|e| crate::BudgetError::Invalid(e.to_string()))
                .and_then(|id| {
                    if sent {
                        self.commit(id, r.cents.saturating_mul(MICROS_PER_CENT))
                    } else {
                        self.release(id)
                    }
                });
        if let Err(e) = out {
            eprintln!("lilith-ledger: settle {} failed: {e}", r.id);
        }
    }
}
