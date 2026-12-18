//! In-flight caps on outbound calls: one process-wide gate ([`crate::MAX_IN_FLIGHT`]) and
//! one gate per capability name (its `max_in_flight`, never above the global cap), so one
//! noisy capability cannot take every global slot. Try-acquire only: a call past either
//! cap gets [`EgressError::Busy`] at once, never a queue. Permits are drop guards, so they
//! free on success, error, timeout, panic and cancellation alike.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::error::EgressError;
use crate::MAX_IN_FLIGHT;

/// The process-wide gate every [`crate::Egress`] shares.
static GLOBAL: AtomicUsize = AtomicUsize::new(0);

/// Per-capability counters, keyed by capability name, process-wide like [`GLOBAL`].
static PER_CAP: OnceLock<Mutex<HashMap<String, Arc<AtomicUsize>>>> = OnceLock::new();

fn counter(name: &str) -> Arc<AtomicUsize> {
    let map = PER_CAP.get_or_init(Default::default);
    // Nothing panics while the lock is held; a poisoned map is still a valid map.
    let mut map = map.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(map.entry(name.to_string()).or_default())
}

/// Take one slot of `used` if below `limit`; never waits.
fn take(used: &AtomicUsize, limit: usize) -> bool {
    used.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
        (n < limit).then_some(n + 1)
    })
    .is_ok()
}

/// One held slot in the capability gate and one in the global gate; drop frees both.
#[derive(Debug)]
pub(crate) struct Permit {
    cap: Arc<AtomicUsize>,
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.cap.fetch_sub(1, Ordering::AcqRel);
        GLOBAL.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Take a slot for capability `name` (limit `cap_limit`, clamped to the global cap), then a
/// global slot. Either refusal is `Busy` naming the capability; a refusal holds nothing.
pub(crate) fn try_acquire(name: &str, cap_limit: usize) -> Result<Permit, EgressError> {
    let busy = |limit, global| EgressError::Busy {
        capability: name.to_string(),
        limit,
        global,
    };
    let cap_limit = cap_limit.min(MAX_IN_FLIGHT);
    let cap = counter(name);
    if !take(&cap, cap_limit) {
        return Err(busy(cap_limit, false));
    }
    if !take(&GLOBAL, MAX_IN_FLIGHT) {
        cap.fetch_sub(1, Ordering::AcqRel);
        return Err(busy(MAX_IN_FLIGHT, true));
    }
    Ok(Permit { cap })
}

/// Calls holding a permit process-wide.
pub(crate) fn in_use() -> usize {
    GLOBAL.load(Ordering::Acquire)
}

/// Calls holding a permit under capability `name`.
pub(crate) fn in_use_for(name: &str) -> usize {
    counter(name).load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::{in_use_for, try_acquire};
    use crate::error::EgressError;

    #[test]
    fn cap_refuses_then_frees_and_panic_frees() {
        let a = try_acquire("unit-a", 2).expect("first");
        let b = try_acquire("unit-a", 2).expect("second");
        let r = try_acquire("unit-a", 2);
        assert!(
            matches!(&r, Err(EgressError::Busy { capability, limit: 2, global: false })
                if capability == "unit-a"),
            "{r:?}"
        );
        assert_eq!(in_use_for("unit-a"), 2, "a refusal holds nothing");
        let other = try_acquire("unit-b", 2).expect("another capability still passes");
        drop((a, other));
        let c = try_acquire("unit-a", 2).expect("freed slot");
        drop((b, c));
        assert_eq!(in_use_for("unit-a"), 0);

        let caught = std::panic::catch_unwind(|| {
            let _p = try_acquire("unit-p", 1).expect("permit");
            panic!("call panics while holding a permit");
        });
        assert!(caught.is_err());
        assert_eq!(in_use_for("unit-p"), 0, "permit frees on panic");
    }

    #[test]
    fn limit_never_above_global() {
        let r = try_acquire("unit-z", 0);
        assert!(
            matches!(r, Err(EgressError::Busy { limit: 0, .. })),
            "{r:?}"
        );
        let p = try_acquire("unit-big", usize::MAX).expect("clamped, still admits");
        drop(p);
        assert_eq!(in_use_for("unit-big"), 0);
    }
}
