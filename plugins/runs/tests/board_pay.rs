//! Paid state per seat: manual marks store method, amount, note, who; every mark is logged.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

fn seat(g: &Rig, dep: &str) -> String {
    let run = g.open_run();
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(&run, "ana", &a).unwrap().id
}

#[test]
fn manual_mark_stores_method_amount_note_and_moves_the_state() {
    let g = rig();
    let s = seat(&g, "ana-kid1");
    let total = g.r.seat(&s).unwrap().total_cents;
    assert_eq!(g.r.paid(&s).unwrap().state, "unpaid");
    g.r.mark(&s, "cash", Some(4000), "at pickup", "staff1")
        .unwrap();
    let p = g.r.paid(&s).unwrap();
    assert_eq!(
        (p.state.as_str(), p.method.as_deref()),
        ("partial", Some("cash"))
    );
    g.set(NOW + 1);
    g.r.mark(&s, "cashapp", Some(total - 4000), "", "staff2")
        .unwrap();
    let p = g.r.paid(&s).unwrap();
    assert_eq!(
        (p.state.as_str(), p.method.as_deref()),
        ("paid", Some("cashapp"))
    );
    let pay = g.r.payments(&s).unwrap();
    assert_eq!(pay.len(), 2);
    assert_eq!(
        (
            pay[0].method.as_str(),
            pay[0].cents,
            pay[0].note.as_str(),
            pay[0].by.as_str()
        ),
        ("cash", 4000, "at pickup", "staff1")
    );
    let paid: Vec<_> =
        g.r.seat_events(&s)
            .unwrap()
            .into_iter()
            .filter(|e| e.0 == "paid")
            .collect();
    assert_eq!(paid.len(), 2);
    assert!(paid[0].3.starts_with("staff1|cash 4000 at pickup"));
    let au = g.audit.lock().unwrap().clone();
    assert_eq!(au.iter().filter(|a| a.1 == "runs.paid").count(), 2);
}

#[test]
fn bad_marks_are_refused_and_change_nothing() {
    let g = rig();
    let s = seat(&g, "bo-kid1");
    for (m, c) in [("venmo", Some(100)), ("cash", Some(0)), ("cash", Some(-5))] {
        assert!(
            matches!(g.r.mark(&s, m, c, "", "staff"), Err(Error::Invalid(_))),
            "{m} {c:?}"
        );
    }
    assert!(matches!(
        g.r.mark("nope", "cash", Some(1), "", "staff"),
        Err(Error::Unknown)
    ));
    assert!(g.r.payments(&s).unwrap().is_empty());
    assert_eq!(g.r.paid(&s).unwrap().state, "unpaid");
}

#[test]
fn comp_and_credit_settle_the_balance() {
    let g = rig();
    let s = seat(&g, "cy-kid1");
    g.r.mark(&s, "comp", None, "staff kid", "admin").unwrap();
    let st = g.r.seat(&s).unwrap();
    assert_eq!(st.paid_cents, st.total_cents);
    assert_eq!(g.r.paid(&s).unwrap().method.as_deref(), Some("comp"));
    let g = rig();
    let s = seat(&g, "di-kid1");
    g.r.mark(&s, "credit", None, "rain check from last week", "admin")
        .unwrap();
    assert_eq!(g.r.paid(&s).unwrap().state, "credit");
}

#[test]
fn a_refund_reads_refunded() {
    let g = rig();
    let s = seat(&g, "ed-kid1");
    g.r.mark(&s, "stripe", None, "", "pay").unwrap();
    g.r.cancel(&s, "ana").unwrap();
    assert_eq!(g.r.paid(&s).unwrap().state, "refunded");
}
