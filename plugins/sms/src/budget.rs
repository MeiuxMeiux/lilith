//! The paid-call seam: every send reserves on the cost ledger before the provider is
//! called, then commits on success or releases on failure. Integer micro-dollars.

use lilith_ledger::{Charge, StoreLedger};

/// Budget scope (and egress capability) of an outbound message.
pub const SCOPE: &str = "sms:send";

/// A ledger for one priced call. `StoreLedger` refuses everything under a $0 cap.
pub trait Budget: Send + Sync {
    /// Hold `micros` under `scope`; returns the hold id, or the refusal text.
    fn reserve(&self, scope: &str, micros: u64) -> Result<String, String>;
    fn commit(&self, hold: &str, micros: u64);
    fn release(&self, hold: &str);
}

impl Budget for StoreLedger {
    fn reserve(&self, scope: &str, micros: u64) -> Result<String, String> {
        let c = Charge {
            scope,
            plugin: crate::PLUGIN,
            provider: scope,
            units: 1,
            micros,
        };
        StoreLedger::reserve(self, &c)
            .map(|h| h.id.to_string())
            .map_err(|e| e.to_string())
    }
    fn commit(&self, hold: &str, micros: u64) {
        settle(hold, |id| StoreLedger::commit(self, id, micros));
    }
    fn release(&self, hold: &str) {
        settle(hold, |id| StoreLedger::release(self, id));
    }
}

/// Settle errors cannot be returned (the message already went or failed); an unsettled
/// hold still expires after the ledger TTL.
fn settle(hold: &str, f: impl FnOnce(lilith_store::Ulid) -> lilith_ledger::Result<()>) {
    let out = hold
        .parse::<lilith_store::Ulid>()
        .map_err(|e| e.to_string())
        .and_then(|id| f(id).map_err(|e| e.to_string()));
    if let Err(e) = out {
        eprintln!("lilith-plugin-sms: ledger settle {hold} failed: {e}");
    }
}
