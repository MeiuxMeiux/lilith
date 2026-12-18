//! Credits at checkout: spent oldest-expiry first up to the balance due, never twice,
//! gone after expiry, logged as a `credit` payment; an untouched credit can become a refund.

mod common;

use common::*;
use lilith_plugin_runs::cancel::Want;
use lilith_plugin_runs::sched::Template;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

/// Three open Nocturne Sunday runs (12-13, 12-20, 12-27).
fn runs(g: &Rig) -> Vec<String> {
    g.r.set_booking(true).unwrap();
    let tp = Template {
        to_day: "2026-12-27".into(),
        ..sunday(240)
    };
    let ids = g.r.generate(&g.r.add_template(&tp).unwrap()).unwrap();
    let e = serde_json::from_str(r#"{"open": true}"#).unwrap();
    ids.iter()
        .for_each(|id| drop(g.r.edit_run(id, &e).unwrap()));
    ids
}

fn hold(g: &Rig, run: &str, dep: &str) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

/// A credit worth one full seat for "ana" (paid, then cancelled early for credit).
fn credit(g: &Rig, run: &str) -> i64 {
    let s = hold(g, run, "ana-old");
    g.r.mark(&s, "cash", None, "", "staff").unwrap();
    g.r.cancel_as(&s, Want::Credit, "ana").unwrap().credit_cents
}

#[test]
fn credit_pays_at_checkout_and_is_never_spent_twice() {
    let g = rig();
    let r = runs(&g);
    let c = credit(&g, &r[0]);
    let (a, b) = (hold(&g, &r[1], "ana-kid1"), hold(&g, &r[1], "ana-kid2"));
    assert!(matches!(
        g.r.use_credit(&a, "bo", "bo"),
        Err(Error::NotGuardian)
    ));
    assert_eq!(g.r.use_credit(&a, "ana", "ana").unwrap(), c);
    assert_eq!(g.r.use_credit(&b, "ana", "ana").unwrap(), 0);
    assert_eq!(g.r.use_credit(&a, "ana", "ana").unwrap(), 0);
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
    assert_eq!(g.r.paid(&a).unwrap().state, "credit");
    let p = g.r.payments(&a).unwrap();
    assert_eq!(
        (p.len(), p[0].method.as_str(), p[0].cents),
        (1, "credit", c)
    );
    assert!(g
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|x| x.1 == "runs.credit_used"));
}

#[test]
fn concurrent_checkouts_cannot_double_spend() {
    let g = rig();
    let r = runs(&g);
    let c = credit(&g, &r[0]);
    let seats = [hold(&g, &r[1], "ana-kid1"), hold(&g, &r[2], "ana-kid2")];
    let spent: i64 = std::thread::scope(|sc| {
        let hs: Vec<_> = seats
            .iter()
            .map(|s| {
                let x = g.r.clone();
                sc.spawn(move || x.use_credit(s, "ana", "ana").unwrap())
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    });
    assert_eq!(spent, c);
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
}

#[test]
fn partial_spend_leaves_the_rest_and_credits_expire() {
    let g = rig();
    let r = runs(&g);
    let c = credit(&g, &r[0]);
    let a = hold(&g, &r[1], "ana-kid1");
    g.r.mark(&a, "cash", Some(c - 2500), "", "staff").unwrap();
    assert_eq!(g.r.use_credit(&a, "ana", "ana").unwrap(), 2500);
    assert_eq!(g.r.credit_balance("ana").unwrap(), c - 2500);
    let left = g.r.credits("ana").unwrap();
    assert_eq!((left.len(), left[0].reason.as_str()), (1, "cancel"));
    // Default expiry: 12 calendar months from the grant.
    g.set(left[0].expires_ms - 1);
    assert_eq!(g.r.credit_balance("ana").unwrap(), c - 2500);
    assert!(left[0].expires_ms > NOW + 364 * DAY && left[0].expires_ms < NOW + 367 * DAY);
    g.set(left[0].expires_ms);
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
}

#[test]
fn an_untouched_credit_can_become_a_refund_once() {
    let g = rig();
    let r = runs(&g);
    let c = credit(&g, &r[0]);
    let id = g.r.credits("ana").unwrap()[0].id.clone();
    let s = g.r.credit_to_refund(&id, "staff").unwrap();
    assert_eq!((s.state.as_str(), s.refund_cents), ("cancelled", c));
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
    assert!(matches!(
        g.r.credit_to_refund(&id, "staff"),
        Err(Error::State)
    ));
}
