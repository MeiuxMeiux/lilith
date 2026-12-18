//! The pending-sign-up sweeper frees stale handles without a new start, and leaves fresh
//! and finished sign-ups alone.

use super::tests_rig::{form, rig};
use super::*;

#[test]
fn sweep_frees_only_stale_pending_signups() {
    let r = rig();
    r.open();
    let (done, _, _) = r.signup("lune");
    r.m.start_signup(&r.store, &r.audit, &form("stale"))
        .unwrap();
    assert_eq!(r.m.sweep_pending(&r.store, &r.audit).unwrap(), 0, "fresh");
    r.clock.advance(PENDING_MS);
    assert_eq!(r.m.sweep_pending(&r.store, &r.audit).unwrap(), 1);
    assert_eq!(
        r.m.sweep_pending(&r.store, &r.audit).unwrap(),
        0,
        "idempotent"
    );
    let q = "SELECT COUNT(*) FROM member_profiles WHERE status = 'abandoned' AND handle IS NULL";
    assert_eq!(r.count(q), 1);
    assert_eq!(r.m.profile(&r.store, done).unwrap().status, "active");
    let freed = r
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Abandoned { .. }))
        .count();
    assert_eq!(freed, 1);
    r.m.start_signup(&r.store, &r.audit, &form("stale"))
        .unwrap();
}
