//! "Rain-check this trip": preview writes nothing; one call cancels the run, credits every
//! paid seat (refund for guardians who asked), one notice per guardian with the next runs,
//! expires the waitlist; a repeat changes nothing.

mod common;

use common::*;
use lilith_plugin_runs::raincheck::RainAsk;
use lilith_plugin_runs::sched::Template;
use lilith_plugin_runs::tx::Ask;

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

fn seat(g: &Rig, run: &str, who: &str, dep: &str, pay: bool) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    let s = g.r.hold(run, who, &a).unwrap().id;
    if pay {
        g.r.mark(&s, "cash", None, "", "staff").unwrap();
    }
    s
}

#[test]
fn rain_check_cancels_credits_notifies_once_and_is_idempotent() {
    let g = rig();
    let r = runs(&g);
    let a1 = seat(&g, &r[0], "ana", "ana-kid1", true);
    seat(&g, &r[0], "ana", "ana-kid2", true);
    seat(&g, &r[0], "bo", "bo-kid1", true);
    seat(&g, &r[0], "cy", "cy-kid1", false);
    let price = g.r.seat(&a1).unwrap().total_cents;
    let ask = RainAsk {
        preview: true,
        notify: true,
        refund: vec!["bo".into()],
    };
    let p = g.r.rain_check_trip(&r[0], &ask, "admin").unwrap();
    assert_eq!(
        (p.seats, p.guardians, p.credit_cents, p.refund_cents),
        (4, 3, 2 * price, price)
    );
    assert_eq!(
        p.next.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        [r[1].as_str(), r[2].as_str()]
    );
    assert_eq!(p.next[0].title, "Nocturne Sunday");
    assert!(!g.r.run(&r[0]).unwrap().cancelled, "preview writes nothing");
    let ask = RainAsk {
        preview: false,
        ..ask
    };
    let o = g.r.rain_check_trip(&r[0], &ask, "admin").unwrap();
    assert_eq!(
        (
            o.seats,
            o.guardians,
            o.credit_cents,
            o.refund_cents,
            o.notified
        ),
        (4, 3, 2 * price, price, 3)
    );
    assert!(g.r.run(&r[0]).unwrap().cancelled);
    assert!(g
        .r
        .board(&r[0])
        .unwrap()
        .iter()
        .all(|s| s.state == "rain_checked"));
    assert_eq!(g.r.credit_balance("ana").unwrap(), 2 * price);
    assert_eq!(
        (
            g.r.credit_balance("bo").unwrap(),
            g.r.credit_balance("cy").unwrap()
        ),
        (0, 0)
    );
    let n = g.r.notices(&r[0]).unwrap();
    assert_eq!(n.len(), 3);
    assert!(n.iter().all(|x| x.1 == "rain_check" && x.2.contains(&r[1])));
    // Again: same totals, no new credit, no new notice.
    assert_eq!(g.r.rain_check_trip(&r[0], &ask, "admin").unwrap(), o);
    assert_eq!(g.r.credit_balance("ana").unwrap(), 2 * price);
    assert_eq!(g.r.notices(&r[0]).unwrap().len(), 3);
    let audits = g
        .audit
        .lock()
        .unwrap()
        .iter()
        .filter(|x| x.1 == "runs.rain_check")
        .count();
    assert_eq!(audits, 1);
}

#[test]
fn rain_check_credit_spends_on_a_next_run_or_turns_into_a_refund() {
    let g = rig();
    let r = runs(&g);
    seat(&g, &r[0], "ana", "ana-kid1", true);
    let ask = RainAsk {
        notify: true,
        ..RainAsk::default()
    };
    let o = g.r.rain_check_trip(&r[0], &ask, "admin").unwrap();
    let next = seat(&g, &r[1], "ana", "ana-kid1", false);
    assert_eq!(g.r.use_credit(&next, "ana", "ana").unwrap(), o.credit_cents);
    let g = rig();
    let r = runs(&g);
    let s = seat(&g, &r[0], "ana", "ana-kid1", true);
    g.r.rain_check_trip(&r[0], &ask, "admin").unwrap();
    let id = g.r.credits("ana").unwrap()[0].id.clone();
    let after = g.r.credit_to_refund(&id, "staff").unwrap();
    assert_eq!((after.id, after.state.as_str()), (s, "rain_checked"));
    assert_eq!(after.refund_cents, after.paid_cents);
}

#[test]
fn rain_check_of_an_unknown_run_is_refused() {
    let g = rig();
    let e = g.r.rain_check_trip("nope", &RainAsk::default(), "admin");
    assert!(matches!(e, Err(lilith_plugin_runs::Error::Unknown)));
}
