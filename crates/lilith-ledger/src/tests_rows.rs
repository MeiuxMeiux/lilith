//! Cap rules, append-only enforcement and the egress trait impl.

use lilith_egress::Ledger;

use crate::tests::{charge, fixture, NOV_END};
use crate::{BudgetError, ManualClock, Period};

const SCOPE: &str = "nocturne.mail";

#[test]
fn rows_cannot_be_deleted_or_rewritten() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    l.set_cap_unchecked(SCOPE, Period::Month, 100, "owner")
        .unwrap();
    let h = l.reserve(&charge(SCOPE, 10)).unwrap();
    l.commit(h.id, 10).unwrap();
    let w = |sql: &str| l.store.write(|t| t.execute(sql, []));
    assert!(w("DELETE FROM ledger_entries WHERE micros >= 0").is_err());
    assert!(w("DELETE FROM ledger_caps WHERE seq > 0").is_err());
    assert!(w("UPDATE ledger_caps SET cap_micros = 999 WHERE seq > 0").is_err());
    assert!(w("UPDATE ledger_entries SET status = 'released' WHERE micros >= 0").is_err());
    assert_eq!(l.cap(SCOPE, Period::Month).unwrap(), Some(100));
}

#[test]
fn egress_trait_settles() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    l.set_cap_unchecked(SCOPE, Period::Month, 50_000, "owner")
        .unwrap(); // 5 cents
    let r = Ledger::reserve(&l, SCOPE, 3).unwrap();
    Ledger::settle(&l, r, true);
    let r = Ledger::reserve(&l, SCOPE, 2).unwrap();
    Ledger::settle(&l, r, false);
    assert_eq!(l.spent(SCOPE, Period::Month).unwrap(), 30_000);
    assert!(Ledger::reserve(&l, SCOPE, 3).is_err());
}

#[test]
fn caps_only_lower_and_day_caps_bind() {
    let clock = ManualClock::at(NOV_END);
    let (_d, l) = fixture(&clock);
    let e = l
        .lower_cap(SCOPE, Period::Month, 1, "agent", &crate::NoAudit)
        .unwrap_err();
    assert!(
        matches!(
            e,
            BudgetError::RaiseRefused {
                current: 0,
                asked: 1,
                ..
            }
        ),
        "{e}"
    );
    l.set_cap_unchecked(SCOPE, Period::Month, 1_000, "owner")
        .unwrap();
    l.lower_cap(SCOPE, Period::Month, 500, "agent", &crate::NoAudit)
        .unwrap();
    assert!(l
        .lower_cap(SCOPE, Period::Month, 501, "agent", &crate::NoAudit)
        .is_err());
    l.lower_cap(SCOPE, Period::Day, 100, "agent", &crate::NoAudit)
        .unwrap();
    let e = l.reserve(&charge(SCOPE, 101)).unwrap_err();
    assert!(
        matches!(e, BudgetError::CapReached { period: "day", .. }),
        "{e}"
    );
    let h = l.reserve(&charge(SCOPE, 100)).unwrap();
    l.commit(h.id, 100).unwrap();
}
