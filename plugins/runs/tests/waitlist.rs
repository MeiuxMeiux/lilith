//! Waitlist offers and expiry; refund tiers; rain check.

mod common;

use common::*;
use lilith_pay::Money;
use lilith_plugin_runs::refund::pct_for;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

fn ask(dep: &str) -> Ask {
    Ask {
        dependent: dep.into(),
        ..Ask::default()
    }
}

#[test]
fn offer_on_a_freed_seat_then_expiry_moves_on() {
    let g = rig();
    let run = g.open_run();
    g.r.set_config("seats", "1").unwrap();
    assert!(matches!(
        g.r.join_waitlist(&run, "b", "b-kid1"),
        Err(Error::Invalid(_))
    ));
    let s = g.r.hold(&run, "a", &ask("a-kid1")).unwrap();
    let wb = g.r.join_waitlist(&run, "b", "b-kid1").unwrap();
    let wc = g.r.join_waitlist(&run, "c", "c-kid1").unwrap();
    g.r.cancel(&s.id, "a").unwrap();
    assert_eq!(
        g.r.waitlist_entry(&wb).unwrap(),
        ("offered".into(), Some(NOW + 12 * HOUR))
    );
    assert!(
        matches!(g.r.hold(&run, "d", &ask("d-kid1")), Err(Error::Full)),
        "offer holds the seat"
    );
    g.set(NOW + 12 * HOUR);
    g.r.tick().unwrap();
    assert_eq!(g.r.waitlist_entry(&wb).unwrap().0, "expired");
    assert_eq!(g.r.waitlist_entry(&wc).unwrap().0, "offered");
    assert!(matches!(
        g.r.accept_offer(&wc, "b", &Ask::default()),
        Err(Error::NotGuardian)
    ));
    let s = g.r.accept_offer(&wc, "c", &Ask::default()).unwrap();
    assert_eq!((s.dependent.as_str(), s.state.as_str()), ("c-kid1", "held"));
    assert_eq!(g.r.waitlist_entry(&wc).unwrap().0, "taken");
}

#[test]
fn refund_tiers_are_data() {
    let tiers = [(72, 100), (24, 50), (0, 0)];
    assert_eq!(
        (
            pct_for(&tiers, 100),
            pct_for(&tiers, 72),
            pct_for(&tiers, 30),
            pct_for(&tiers, 2)
        ),
        (100, 100, 50, 0)
    );
    let g = rig();
    let run = g.open_run(); // starts 124 h after NOW
    let s = g.r.hold(&run, "a", &ask("a-kid1")).unwrap();
    g.r.mark_paid(&s.id, "cash", Money(10000), "front desk", "admin")
        .unwrap();
    g.set(NOW + 76 * HOUR); // 48 h before
    assert_eq!(g.r.cancel(&s.id, "a").unwrap().refund_cents, 5000);
    g.r.set_refund_tier(48, 75).unwrap();
    let s = g.r.hold(&run, "b", &ask("b-kid1")).unwrap();
    g.r.mark_paid(&s.id, "cash", Money(10000), "", "admin")
        .unwrap();
    assert_eq!(g.r.cancel(&s.id, "b").unwrap().refund_cents, 7500);
    assert!(matches!(g.r.cancel(&s.id, "b"), Err(Error::State)));
}

#[test]
fn rain_check_cancels_the_run_with_operator_refund() {
    let g = rig();
    let run = g.open_run();
    let s = g.r.hold(&run, "a", &ask("a-kid1")).unwrap();
    g.r.mark_paid(&s.id, "comp", Money(10000), "", "admin")
        .unwrap();
    let out = g.r.rain_check(&run, "admin").unwrap();
    assert_eq!(
        (out[0].state.as_str(), out[0].refund_cents),
        ("rain_checked", 10000)
    );
    assert!(g.r.run(&run).unwrap().cancelled);
    assert!(matches!(
        g.r.hold(&run, "b", &ask("b-kid1")),
        Err(Error::Closed)
    ));
}
