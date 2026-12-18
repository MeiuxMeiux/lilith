//! lilith-egress: the only door to the internet. Every outbound HTTP call in the
//! workspace goes through [`Egress::send`] (`scripts/egress.sh` fails the check on any
//! other HTTP client). A call names a capability; the capability's host allowlist,
//! the private-address guard (IP literals up front, DNS answers at resolve time, so the
//! connect uses only vetted IPs), per-hop redirect re-checks, one deadline for the whole
//! call (every hop), a per-capability and a process-wide in-flight cap and a streamed size cap all apply.
//! Paid capabilities reserve with the caller's [`Ledger`] before each hop leaves.
//! Tests run in replay mode from recorded fixtures and never touch the network.

mod check;
mod egress;
mod error;
mod follow;
pub mod guard;
mod inflight;
mod ledger;
mod mode;
mod policy;
pub mod replay;
pub mod resolve;
mod secret_form;
mod secret_hdr;
mod transport;

pub use check::check;
pub use egress::Egress;
pub use error::EgressError;
pub use ledger::{Ledger, LedgerRefusal, Reservation, ZeroCap};
pub use policy::{Capability, Registry};
pub use reqwest::Method;
pub use resolve::{Lookup, LookupFuture, SystemLookup};
pub use secret_form::SecretForm;
pub use secret_hdr::{parse_ref, RefForm, SecretHeader, BEARER_REF, SECRET_REF};
pub use transport::{Request, Response};

/// Redirect hops followed per request; one more is refused.
pub const MAX_REDIRECTS: usize = 3;

/// Outbound calls in flight across the whole process; one more gets `EgressError::Busy`.
pub const MAX_IN_FLIGHT: usize = 64;

/// Default in-flight share of one capability (`Capability::max_in_flight`), so one noisy
/// capability cannot starve the rest of the [`MAX_IN_FLIGHT`] slots.
pub const CAP_IN_FLIGHT: usize = 16;

/// Calls holding an in-flight permit right now (diagnostics and tests).
pub fn in_flight() -> usize {
    inflight::in_use()
}

/// Calls holding an in-flight permit under capability `name` right now.
pub fn in_flight_for(name: &str) -> usize {
    inflight::in_use_for(name)
}
