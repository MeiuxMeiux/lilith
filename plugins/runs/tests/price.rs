//! Price: list + named promo frozen at hold; promo kinds; per-run beats global; sibling
//! and coupon stack only by the coupon's admin rule; add-ons flat/zone with a cap.

mod common;

use common::*;
use lilith_plugin_runs::price::Promo;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

fn ask(dep: &str) -> Ask {
    Ask {
        dependent: dep.into(),
        ..Ask::default()
    }
}

fn promo(kind: &str, value: i64, run: Option<&str>) -> Promo {
    Promo {
        name: format!("Nocturne {kind}"),
        kind: kind.into(),
        value,
        run: run.map(Into::into),
        starts_ms: 0,
        ends_ms: None,
    }
}

#[test]
fn seeded_list_and_launch_promo_frozen_at_hold() {
    let g = rig();
    let run = g.open_run();
    let s = g.r.hold(&run, "ana", &ask("ana-kid1")).unwrap();
    assert_eq!(
        (s.list_cents, s.price_cents, s.total_cents),
        (12000, 10000, 10000)
    );
    assert_eq!(s.promo.as_deref(), Some("Launch special"));
    g.r.set_promo_active("seed-launch", false).unwrap();
    g.r.set_config("list_cents", "15000").unwrap();
    assert_eq!(g.r.seat(&s.id).unwrap().total_cents, 10000, "frozen");
    let q = g.r.quote(&run, "bo", "bo-kid1", None).unwrap();
    assert_eq!((q.price_cents, q.promo), (15000, None));
}

#[test]
fn promo_kinds_and_per_run_beats_global() {
    let g = rig();
    let run = g.open_run();
    g.r.set_promo_active("seed-launch", false).unwrap();
    let id = g.r.add_promo(&promo("off", 2500, None)).unwrap();
    assert_eq!(
        g.r.quote(&run, "a", "a-kid1", None).unwrap().price_cents,
        9500
    );
    g.r.set_promo_active(&id, false).unwrap();
    g.r.add_promo(&promo("pct", 20, None)).unwrap();
    assert_eq!(
        g.r.quote(&run, "a", "a-kid1", None).unwrap().price_cents,
        9600
    );
    g.r.add_promo(&promo("fixed", 8000, Some(&run))).unwrap();
    let q = g.r.quote(&run, "a", "a-kid1", None).unwrap();
    assert_eq!(
        (q.price_cents, q.promo.as_deref()),
        (8000, Some("Nocturne fixed"))
    );
    let mut late = promo("fixed", 1, None);
    late.starts_ms = NOW + DAY;
    g.r.add_promo(&late).unwrap();
    assert_eq!(
        g.r.quote(&run, "a", "a-kid1", None).unwrap().price_cents,
        8000,
        "not started"
    );
}

#[test]
fn sibling_and_coupon_stack_only_by_rule() {
    let g = rig();
    let run = g.open_run();
    g.r.set_config("sibling_on", "true").unwrap();
    g.r.add_coupon("nocturne5", "off", 500, None, false)
        .unwrap();
    g.r.add_coupon("NOCTURNE30", "off", 3000, None, false)
        .unwrap();
    g.r.add_coupon("STACK5", "off", 500, None, true).unwrap();
    g.r.hold(&run, "ana", &ask("ana-kid1")).unwrap();
    let q = |c: &str| {
        g.r.quote(&run, "ana", "ana-kid2", Some(c))
            .unwrap()
            .discount_cents
    };
    assert_eq!(
        g.r.quote(&run, "ana", "ana-kid2", None)
            .unwrap()
            .discount_cents,
        1000
    );
    assert_eq!(q("NOCTURNE5"), 1000, "larger of sibling 1000 and code 500");
    assert_eq!(q("nocturne30"), 3000);
    assert_eq!(q("stack5"), 1500, "admin rule: stacks");
    assert!(matches!(
        g.r.quote(&run, "ana", "ana-kid2", Some("NOPE")),
        Err(Error::Coupon)
    ));
}

#[test]
fn coupon_max_uses_counted_in_the_hold() {
    let g = rig();
    let run = g.open_run();
    g.r.add_coupon("ONCE", "pct", 50, Some(1), false).unwrap();
    let a = Ask {
        coupon: Some("once".into()),
        ..ask("a-kid1")
    };
    assert_eq!(g.r.hold(&run, "a", &a).unwrap().total_cents, 5000);
    let b = Ask {
        coupon: Some("ONCE".into()),
        ..ask("b-kid1")
    };
    assert!(matches!(g.r.hold(&run, "b", &b), Err(Error::Coupon)));
}
