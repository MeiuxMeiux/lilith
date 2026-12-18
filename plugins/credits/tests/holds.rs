//! Reserve -> settle | release | expire | refund, and oldest-expiring-first spending.

mod common;

use common::{ada, quiet, rig, spend, to_midnight, NOW};
use lilith_plugin_credits::{CreditError, DAY_MS};

#[test]
fn release_after_a_failure_restores_the_balance_exactly() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 7, Some(NOW + DAY_MS))
        .unwrap();
    c.admin_grant(&ada(), "nocturne-admin", 5, None).unwrap();
    let before = c.balance(&ada()).unwrap();
    let h = c.reserve(&spend(&ada(), 9)).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), before - 9);
    // The work failed: give the units back.
    c.release(h.id).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), before);
    assert!(
        matches!(c.settle(h.id), Err(CreditError::Closed { status, .. }) if status == "released")
    );
}

#[test]
fn settle_spends_and_refund_gives_back_once() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 10, None).unwrap();
    let h = c.reserve(&spend(&ada(), 4)).unwrap();
    assert!(matches!(c.refund(h.id), Err(CreditError::Invalid(_))));
    c.settle(h.id).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), 6);
    assert!(matches!(c.release(h.id), Err(CreditError::Closed { .. })));
    c.refund(h.id).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), 10);
    assert!(matches!(
        c.refund(h.id),
        Err(CreditError::AlreadyRefunded(_))
    ));
    assert_eq!(c.balance(&ada()).unwrap(), 10);
}

#[test]
fn an_unsettled_hold_expires_and_cannot_settle_late() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 5, None).unwrap();
    let h = c.reserve(&spend(&ada(), 5)).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), 0);
    r.clock.advance(c.config().hold_ttl_ms);
    assert_eq!(c.balance(&ada()).unwrap(), 5);
    assert!(
        matches!(c.settle(h.id), Err(CreditError::Closed { status, .. }) if status == "expired")
    );
}

#[test]
fn purchases_are_idempotent_on_the_order_ref() {
    let r = rig(quiet());
    assert!(r
        .credits
        .purchase(&ada(), "nocturne-order-1", 5, None)
        .unwrap());
    assert!(!r
        .credits
        .purchase(&ada(), "nocturne-order-1", 5, None)
        .unwrap());
    assert_eq!(r.credits.balance(&ada()).unwrap(), 5);
    assert!(r
        .credits
        .purchase(&ada(), "nocturne-order-2", 0, None)
        .is_err());
}

#[test]
fn spending_takes_the_oldest_expiring_grant_first() {
    let r = rig(quiet());
    let c = &r.credits;
    let soon = NOW + to_midnight(NOW);
    // Granted in the "wrong" order: the keeper first, then the one about to lapse.
    c.admin_grant(&ada(), "nocturne-admin", 10, None).unwrap();
    c.purchase(&ada(), "nocturne-order-late", 10, Some(soon + 2 * DAY_MS))
        .unwrap();
    c.purchase(&ada(), "nocturne-order-soon", 10, Some(soon))
        .unwrap();
    let h = c.reserve(&spend(&ada(), 15)).unwrap();
    c.settle(h.id).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), 15);
    // "soon" lapses: it was fully spent, so nothing is lost.
    r.clock.advance(to_midnight(NOW));
    assert_eq!(c.balance(&ada()).unwrap(), 15);
    // "late" lapses with its 5 unspent units; the never-expiring 10 remain untouched.
    r.clock.advance(2 * DAY_MS);
    assert_eq!(c.balance(&ada()).unwrap(), 10);
}

#[test]
fn unknown_holds_and_empty_spends_are_refused() {
    let r = rig(quiet());
    let id = lilith_store::Ulid::new();
    assert!(matches!(
        r.credits.settle(id),
        Err(CreditError::UnknownHold(_))
    ));
    assert!(matches!(
        r.credits.reserve(&spend(&ada(), 0)),
        Err(CreditError::Invalid(_))
    ));
    assert!(matches!(
        r.credits.reserve(&spend(&ada(), 1)),
        Err(CreditError::Insufficient { have: 0, asked: 1 })
    ));
}
