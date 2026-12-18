//! Ledger hook. The caller supplies the implementation (K1-08); egress only calls it.
//! A paid capability reserves its cost before each hop (redirects included) leaves and
//! settles the reservation afterwards; a refused reservation means no request.

use std::fmt;

/// Opaque handle for one reservation (one hop of a paid call), returned by [`Ledger::reserve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    pub id: String,
    pub cents: u64,
}

/// Why the ledger refused a reservation (cap reached, ledger offline, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerRefusal(pub String);

impl fmt::Display for LedgerRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Implemented by the spend ledger. Calls must be cheap and must not do network I/O.
pub trait Ledger: Send + Sync + fmt::Debug {
    /// Reserve `cents` for one call of `capability`. Refuse when the cap would be passed.
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal>;
    /// Close a reservation. `sent` is false when the request never reached the network.
    fn settle(&self, reservation: Reservation, sent: bool);
}

/// The default ledger: every paid call is refused ($0 cap until a real ledger is wired).
#[derive(Debug, Default, Clone, Copy)]
pub struct ZeroCap;

impl Ledger for ZeroCap {
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        Err(LedgerRefusal(format!(
            "{capability}: {cents}c over the $0 default cap"
        )))
    }

    fn settle(&self, _reservation: Reservation, _sent: bool) {}
}
