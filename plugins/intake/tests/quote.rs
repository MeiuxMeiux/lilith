//! Quotes: frozen lilith-pricing snapshots (UPDATE/DELETE refused by triggers), new
//! revisions on re-quote, pricing refusals write nothing.

mod common;

use common::{book, policy, request, rig, DAY};
use lilith_plugin_intake::{IntakeError, Status};
use lilith_pricing::QuoteRequest;

#[test]
fn snapshot_is_the_priced_quote_in_integer_cents() {
    let r = rig();
    let id = r.inquiry();
    let q = r
        .intake
        .quote(id, &book(), &policy(), &request(), DAY)
        .unwrap();
    let expect = lilith_pricing::quote(&book(), &request(), &policy()).unwrap();
    assert_eq!(q.quote, expect);
    assert_eq!(q.total_cents, 2 * 8000 + 4900);
    assert_eq!(q.rev, 1);
    assert_eq!(r.intake.latest_quote(id).unwrap(), Some(q));
    assert_eq!(r.intake.inquiry(id).unwrap().status, Status::Quoted);
}

#[test]
fn snapshot_update_and_delete_are_refused_by_the_database() {
    let r = rig();
    let id = r.quoted(DAY);
    let before = r.intake.latest_quote(id).unwrap().unwrap();
    for sql in [
        "UPDATE intake_quotes SET total_cents = 1",
        "UPDATE intake_quotes SET snapshot = '{}'",
        "UPDATE intake_quotes SET expires_ms = expires_ms + 86400000",
        "DELETE FROM intake_quotes WHERE rev >= 1",
    ] {
        let e = r.store.write(|t| t.execute(sql, [])).unwrap_err();
        assert!(e.to_string().contains("frozen"), "{sql}: {e}");
    }
    assert_eq!(r.intake.latest_quote(id).unwrap().unwrap(), before);
}

#[test]
fn requote_adds_a_revision_and_keeps_the_old_one() {
    let r = rig();
    let id = r.quoted(DAY);
    let fewer = QuoteRequest::from_json(r#"{"lines":[{"sku":"NOC-SETUP","qty":1}]}"#).unwrap();
    let q2 = r.intake.quote(id, &book(), &policy(), &fewer, DAY).unwrap();
    assert_eq!((q2.rev, q2.total_cents), (2, 8000));
    let (n,) = r
        .store
        .read(|t| t.one::<(i64,)>("SELECT COUNT(*) FROM intake_quotes", []))
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(r.intake.latest_quote(id).unwrap().unwrap().rev, 2);
}

#[test]
fn pricing_refusal_writes_nothing() {
    let r = rig();
    let id = r.inquiry();
    let bad = QuoteRequest::from_json(r#"{"lines":[{"sku":"NOC-NOPE","qty":1}]}"#).unwrap();
    let e = r
        .intake
        .quote(id, &book(), &policy(), &bad, DAY)
        .unwrap_err();
    assert!(matches!(e, IntakeError::Pricing(_)), "{e}");
    let e = r
        .intake
        .quote(id, &book(), &policy(), &request(), 0)
        .unwrap_err();
    assert!(matches!(e, IntakeError::Invalid(_)), "{e}");
    assert_eq!(r.intake.latest_quote(id).unwrap(), None);
    assert_eq!(r.intake.inquiry(id).unwrap().status, Status::New);
    assert_eq!(r.intake.events(id).unwrap().len(), 1);
}
