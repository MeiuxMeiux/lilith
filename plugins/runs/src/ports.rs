//! Host ports: session + live RBAC + guardianship, requirement providers (the confirm
//! gate), and the crew capacity input (stub until the crew plugin lands).

use axum::http::HeaderMap;

use crate::model::{Error, Result};
use crate::Runs;

/// Host services, read live per request.
pub trait Host: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Does `guardian` own dependent `dependent`? Never assumed.
    fn owns(&self, guardian: &str, dependent: &str) -> bool;
    /// Has this session passed a fresh passkey step-up (publishing the cancel policy)? A host
    /// without step-up never has.
    fn stepped_up(&self, _head: &HeaderMap) -> bool {
        false
    }
}

/// One requirement a seat needs before `confirmed` (a waiver valid at the run date, an
/// attestation, a staff check). Asked inside the confirm transaction.
pub trait Requirement: Send + Sync {
    /// A short stable name, returned when it says no.
    fn name(&self) -> &str;
    /// Does `dependent` meet it for a run starting at `at_ms`?
    fn ok(&self, dependent: &str, at_ms: i64) -> bool;
}

/// The crew's seat limit for a run (adult ratio etc.). It may only lower capacity:
/// the effective capacity is `min(run seats, crew cap)`.
pub trait Crew: Send + Sync {
    fn cap(&self, run: &str) -> Option<i64>;
}

/// Another booker of the same resource (charters on the one bus): is it taken in
/// `[start, end)` ms? Asked inside the run's write transaction, so whoever writes second
/// sees the first; doubt must answer yes.
pub type Busy = std::sync::Arc<dyn Fn(i64, i64) -> bool + Send + Sync>;

/// No crew plugin yet: no limit beyond the run's seats.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCrew;

impl Crew for NoCrew {
    fn cap(&self, _run: &str) -> Option<i64> {
        None
    }
}

impl Runs {
    /// Runs may not be generated, moved or opened over `busy` time.
    pub fn with_busy(mut self, busy: Busy) -> Self {
        self.busy = Some(busy);
        self
    }
    /// The one overlap rule every run write asks.
    pub(crate) fn clear(&self, day: &str, starts: i64, ends: i64) -> Result<()> {
        match self.busy.as_ref().is_some_and(|b| b(starts, ends)) {
            true => Err(Error::Overlap(day.into())),
            false => Ok(()),
        }
    }
}
