//! Cancel policy as versioned admin data: hidden until published, bookings record the
//! version, a cancel follows the seat's version (>= cutoff refund or credit by choice,
//! < cutoff credit only, no-show nothing).

mod common;

use common::*;
use lilith_plugin_runs::cancel::Want;
use lilith_plugin_runs::policy_rules::Rules;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

/// A held, fully paid seat on the open Nocturne run; returns (run, seat).
fn paid(g: &Rig, dep: &str) -> (String, String) {
    let run = g.open_run();
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    let s = g.r.hold(&run, "ana", &a).unwrap().id;
    g.r.mark(&s, "cash", None, "", "staff").unwrap();
    (run, s)
}

fn starts(g: &Rig, run: &str) -> i64 {
    g.r.run(run).unwrap().starts_ms
}

#[test]
fn policy_is_hidden_until_published_and_versions_are_kept() {
    let g = rig();
    assert_eq!(g.r.public_policy().unwrap(), None);
    let p = g.r.policy().unwrap();
    assert_eq!(
        (p.version, p.published, p.rules),
        (1, false, Rules::default())
    );
    let mut r = Rules {
        cutoff_hours: 24,
        ..Rules::default()
    };
    assert!(matches!(
        g.r.save_policy(&r, "short", "admin"),
        Err(Error::Invalid(_))
    ));
    r.late = "refund".into();
    assert!(matches!(
        g.r.save_policy(&r, "Long enough policy text.", "admin"),
        Err(Error::Invalid(_))
    ));
    r.late = "none".into();
    let p =
        g.r.save_policy(&r, "Cancel a day ahead for anything back.", "admin")
            .unwrap();
    assert_eq!((p.version, p.published, p.versions.len()), (2, false, 2));
    assert_eq!(g.r.public_policy().unwrap(), None);
    let p = g.r.publish_policy(2, "admin").unwrap();
    assert!(p.published && p.versions[0].published && !p.versions[1].published);
    let (v, text) = g.r.public_policy().unwrap().unwrap();
    assert_eq!(
        (v, text.as_str()),
        (2, "Cancel a day ahead for anything back.")
    );
    assert!(matches!(
        g.r.publish_policy(9, "admin"),
        Err(Error::Unknown)
    ));
    assert!(g
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.1 == "runs.policy_published"));
}

#[test]
fn early_cancel_is_refund_or_credit_by_choice() {
    let g = rig();
    let (_, s) = paid(&g, "ana-kid1");
    let total = g.r.seat(&s).unwrap().total_cents;
    let o = g.r.cancel_as(&s, Want::Refund, "ana").unwrap();
    assert_eq!(
        (o.seat.state.as_str(), o.refund_cents, o.credit_cents),
        ("cancelled", total, 0)
    );
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
    let g = rig();
    let (_, s) = paid(&g, "ana-kid1");
    let o = g.r.cancel_as(&s, Want::Credit, "ana").unwrap();
    assert_eq!((o.refund_cents, o.credit_cents), (0, total));
    assert_eq!(g.r.credit_balance("ana").unwrap(), total);
    assert!(matches!(
        g.r.cancel_as(&s, Want::Credit, "ana"),
        Err(Error::State)
    ));
    assert_eq!(g.r.credit_balance("ana").unwrap(), total);
}

#[test]
fn late_cancel_is_credit_only_under_the_accepted_version() {
    let g = rig();
    let (run, s) = paid(&g, "ana-kid1");
    assert_eq!(g.r.accepted_policy(&s).unwrap(), 1);
    // A later version (cutoff 24 h, late = nothing) does not change this booking's terms.
    let r = Rules {
        cutoff_hours: 24,
        late: "none".into(),
        ..Rules::default()
    };
    g.r.save_policy(&r, "Cancel a day ahead for anything back.", "admin")
        .unwrap();
    g.r.publish_policy(2, "admin").unwrap();
    g.set(starts(&g, &run) - 30 * HOUR);
    assert!(matches!(
        g.r.cancel_as(&s, Want::Refund, "ana"),
        Err(Error::Invalid(_))
    ));
    assert_eq!(g.r.seat(&s).unwrap().state, "held");
    let o = g.r.cancel_as(&s, Want::Credit, "ana").unwrap();
    assert_eq!((o.refund_cents, o.credit_cents), (0, o.seat.paid_cents));
    // New bookings accept version 2, and follow it.
    let a = Ask {
        dependent: "ana-kid2".into(),
        ..Ask::default()
    };
    let s2 = g.r.hold(&run, "ana", &a).unwrap().id;
    g.r.mark(&s2, "cash", None, "", "staff").unwrap();
    assert_eq!(g.r.accepted_policy(&s2).unwrap(), 2);
    g.set(starts(&g, &run) - 10 * HOUR);
    let o = g.r.cancel_as(&s2, Want::Credit, "ana").unwrap();
    assert_eq!((o.refund_cents, o.credit_cents), (0, 0));
}

#[test]
fn no_show_gets_nothing_once_and_only_after_the_start() {
    let g = rig();
    let (run, s) = paid(&g, "ana-kid1");
    g.pass("ana-kid1");
    g.r.confirm(&s, "staff").unwrap();
    assert!(matches!(g.r.no_show(&s, "staff"), Err(Error::State)));
    g.set(starts(&g, &run) + HOUR);
    let o = g.r.no_show(&s, "staff").unwrap();
    assert_eq!((o.refund_cents, o.credit_cents), (0, 0));
    assert!(matches!(g.r.no_show(&s, "staff"), Err(Error::State)));
    assert_eq!(g.r.credit_balance("ana").unwrap(), 0);
}
