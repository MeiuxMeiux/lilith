//! Ledger behaviour on a temp-dir database (never a real one).

use std::sync::Arc;

use lilith_egress::Ledger;
use lilith_store::Store;

use crate::{BudgetError, Charge, ManualClock, Period, StoreLedger};

// 2026-11-30T23:59:59.999Z: one ms before the December rollover.
pub(crate) const NOV_END: u64 = 1_796_083_199_999;
const SCOPE: &str = "nocturne.mail";

pub(crate) fn fixture(clock: &ManualClock) -> (tempfile::TempDir, StoreLedger) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite");
    crate::install(&db).unwrap();
    let store = Store::open(&db).unwrap();
    (dir, StoreLedger::with_clock(store, Arc::new(clock.clone())))
}

pub(crate) fn charge(scope: &str, micros: u64) -> Charge<'_> {
    Charge {
        scope,
        plugin: "nocturne",
        provider: "mailer",
        units: 1,
        micros,
    }
}

fn capped(err: BudgetError) -> bool {
    matches!(err, BudgetError::CapReached { .. })
}

#[test]
fn zero_cap_blocks_every_paid_call() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    assert_eq!(l.cap(SCOPE, Period::Month).unwrap(), Some(0));
    let e = l.reserve(&charge(SCOPE, 1)).unwrap_err();
    assert!(
        matches!(e, BudgetError::CapReached { cap_micros: 0, .. }),
        "{e}"
    );
    assert!(
        Ledger::reserve(&l, SCOPE, 1).is_err(),
        "egress path refused too"
    );
    l.set_cap_unchecked(SCOPE, Period::Month, 0, "owner")
        .unwrap();
    assert!(capped(l.reserve(&charge(SCOPE, 1)).unwrap_err()));
    l.set_cap_unchecked(SCOPE, Period::Month, 10, "owner")
        .unwrap();
    assert!(
        capped(l.reserve(&charge("nocturne.art", 1)).unwrap_err()),
        "other scope $0"
    );
}

#[test]
fn reserve_commit_release() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    l.set_cap_unchecked(SCOPE, Period::Month, 100, "owner")
        .unwrap();
    let a = l.reserve(&charge(SCOPE, 60)).unwrap();
    assert!(capped(l.reserve(&charge(SCOPE, 50)).unwrap_err()));
    l.release(a.id).unwrap();
    assert!(matches!(
        l.release(a.id),
        Err(BudgetError::AlreadySettled(_))
    ));
    let b = l.reserve(&charge(SCOPE, 50)).unwrap();
    assert!(matches!(
        l.commit(b.id, 51),
        Err(BudgetError::OverReservation { .. })
    ));
    l.commit(b.id, 40).unwrap();
    assert!(matches!(
        l.commit(b.id, 40),
        Err(BudgetError::AlreadySettled(_))
    ));
    assert_eq!(l.spent(SCOPE, Period::Month).unwrap(), 40);
    let unknown = lilith_store::Ulid::new();
    assert!(matches!(
        l.release(unknown),
        Err(BudgetError::UnknownReservation(_))
    ));
}

#[test]
fn monthly_rollover() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    l.set_cap_unchecked(SCOPE, Period::Month, 100, "owner")
        .unwrap();
    let h = l.reserve(&charge(SCOPE, 100)).unwrap();
    l.commit(h.id, 100).unwrap();
    assert!(capped(l.reserve(&charge(SCOPE, 1)).unwrap_err()));
    clock.advance(1); // 2026-12-01T00:00:00Z
    assert_eq!(l.spent(SCOPE, Period::Month).unwrap(), 0);
    let h = l.reserve(&charge(SCOPE, 100)).unwrap();
    l.commit(h.id, 100).unwrap();
    assert!(capped(l.reserve(&charge(SCOPE, 1)).unwrap_err()));
}

#[test]
fn expired_holds_are_released_not_deleted() {
    let clock = ManualClock::at(NOV_END - 10_000);
    let (_d, l) = fixture(&clock);
    let l = l.ttl_ms(1_000);
    l.set_cap_unchecked(SCOPE, Period::Month, 100, "owner")
        .unwrap();
    let stale = l.reserve(&charge(SCOPE, 100)).unwrap();
    assert!(capped(l.reserve(&charge(SCOPE, 1)).unwrap_err()));
    clock.advance(1_000);
    assert_eq!(l.expire_due().unwrap(), 1);
    let fresh = l.reserve(&charge(SCOPE, 100)).unwrap();
    assert!(matches!(
        l.release(stale.id),
        Err(BudgetError::AlreadySettled(_))
    ));
    l.commit(stale.id, 100).unwrap(); // a late real spend is still recorded
    l.release(fresh.id).unwrap();
    let rows = l
        .store
        .read(|t| t.one::<(i64,)>("SELECT COUNT(*) FROM ledger_entries", []));
    assert_eq!(rows.unwrap().0, 2);
    assert_eq!(l.spent(SCOPE, Period::Month).unwrap(), 100);
}
