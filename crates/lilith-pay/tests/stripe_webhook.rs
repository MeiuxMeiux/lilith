//! DD-12 webhook: signature, freshness, replay guard, unknown events, amount checks.
mod stripe_kit;
use lilith_pay::stripe::{MemSeen, Outcome, Webhook};
use lilith_pay::{Currency, Ledger, MemLedger, Money, Payment, PaymentId, Status};
use std::sync::Arc;
use stripe_kit::{event, session, sign, KeySigner, NOW, WHSEC};

const DONE: &str = "checkout.session.completed";

/// A webhook over a ledger holding one pending 4500-cent USD payment; returns its id.
fn rig() -> (Webhook, Arc<MemLedger>, String) {
    let ledger = Arc::new(MemLedger::new());
    let id = ledger.next_id("stripe").unwrap();
    let usd = Currency::parse("USD").unwrap();
    let p = Payment::pending(id.clone(), Money(4500), usd, "night-run-7").unwrap();
    ledger.insert(p).unwrap();
    let seen = Arc::new(MemSeen::default());
    let wh = Webhook {
        ledger: ledger.clone(),
        seen,
        test_mode: true,
    };
    (wh, ledger, id.0)
}

fn status(l: &MemLedger, id: &str) -> Status {
    l.get(&PaymentId(id.to_owned())).unwrap().status()
}

fn deliver(wh: &Webhook, body: &str, hdr: &str) -> (u16, Outcome) {
    let v = wh.handle(&KeySigner(WHSEC), hdr, body.as_bytes(), NOW);
    (v.status, v.outcome)
}

#[test]
fn paid_session_captures_once() {
    let (wh, l, id) = rig();
    let body = event("evt_1", DONE, &session(&id, 4500, "usd"));
    assert_eq!(
        deliver(&wh, &body, &sign(&body, NOW)),
        (200, Outcome::Applied)
    );
    let p = l.get(&PaymentId(id)).unwrap();
    assert_eq!((p.status(), p.captured()), (Status::Captured, Money(4500)));
    assert_eq!(p.operator_ref(), Some("pi_test_nocturne_0001"));
}

#[test]
fn bad_signature_is_400_and_untouched() {
    let (wh, l, id) = rig();
    let body = event("evt_1", DONE, &session(&id, 4500, "usd"));
    let forged = sign(&body.replace("4500", "4501"), NOW);
    assert_eq!(deliver(&wh, &body, &forged), (400, Outcome::BadSignature));
    assert_eq!(deliver(&wh, &body, "t=1,v1=zz").0, 400);
    assert_eq!(deliver(&wh, &body, "").0, 400);
    assert_eq!(status(&l, &id), Status::Pending);
}

#[test]
fn old_timestamp_is_400() {
    let (wh, l, id) = rig();
    let body = event("evt_1", DONE, &session(&id, 4500, "usd"));
    let old = NOW - 301;
    assert_eq!(
        deliver(&wh, &body, &sign(&body, old)),
        (400, Outcome::Stale)
    );
    let ahead = NOW + 301;
    assert_eq!(
        deliver(&wh, &body, &sign(&body, ahead)),
        (400, Outcome::Stale)
    );
    assert_eq!(status(&l, &id), Status::Pending);
}

#[test]
fn replay_is_ignored() {
    let (wh, l, id) = rig();
    let body = event("evt_1", DONE, &session(&id, 4500, "usd"));
    let hdr = sign(&body, NOW);
    assert_eq!(deliver(&wh, &body, &hdr).1, Outcome::Applied);
    assert_eq!(deliver(&wh, &body, &hdr), (200, Outcome::Duplicate));
    // Same session under a new event id: still one capture.
    let again = event("evt_2", DONE, &session(&id, 4500, "usd"));
    assert_eq!(
        deliver(&wh, &again, &sign(&again, NOW)),
        (200, Outcome::Duplicate)
    );
    assert_eq!(l.get(&PaymentId(id)).unwrap().captured(), Money(4500));
}

#[test]
fn unknown_event_is_200_noop() {
    let (wh, l, id) = rig();
    let body = event("evt_9", "customer.created", r#"{"id":"cus_test_1"}"#);
    assert_eq!(
        deliver(&wh, &body, &sign(&body, NOW)),
        (200, Outcome::Ignored)
    );
    assert_eq!(status(&l, &id), Status::Pending);
}

#[test]
fn amount_or_currency_mismatch_is_refused() {
    let (wh, l, id) = rig();
    let short = event("evt_1", DONE, &session(&id, 450, "usd"));
    let v = deliver(&wh, &short, &sign(&short, NOW));
    assert_eq!(v, (400, Outcome::Refused("amount mismatch")));
    let eur = event("evt_2", DONE, &session(&id, 4500, "eur"));
    let v = deliver(&wh, &eur, &sign(&eur, NOW));
    assert_eq!(v, (400, Outcome::Refused("currency mismatch")));
    assert_eq!(status(&l, &id), Status::Pending);
}

#[test]
fn live_event_in_test_mode_is_refused() {
    let (wh, l, id) = rig();
    let body = event("evt_1", DONE, &session(&id, 4500, "usd")).replace("false", "true");
    let v = deliver(&wh, &body, &sign(&body, NOW));
    assert_eq!(v, (400, Outcome::Refused("mode mismatch")));
    assert_eq!(status(&l, &id), Status::Pending);
}

#[test]
fn expired_session_voids_pending() {
    let (wh, l, id) = rig();
    let obj = format!(r#"{{"id":"cs_test_x","client_reference_id":"{id}"}}"#);
    let body = event("evt_3", "checkout.session.expired", &obj);
    assert_eq!(
        deliver(&wh, &body, &sign(&body, NOW)),
        (200, Outcome::Applied)
    );
    assert_eq!(status(&l, &id), Status::Voided);
}

#[test]
fn unpaid_or_foreign_session_is_ignored() {
    let (wh, l, id) = rig();
    let unpaid = session(&id, 4500, "usd").replace("\"paid\"", "\"unpaid\"");
    let body = event("evt_4", DONE, &unpaid);
    assert_eq!(deliver(&wh, &body, &sign(&body, NOW)).1, Outcome::Ignored);
    let other = event("evt_5", DONE, &session("other-app-1", 4500, "usd"));
    assert_eq!(deliver(&wh, &other, &sign(&other, NOW)).1, Outcome::Ignored);
    assert_eq!(status(&l, &id), Status::Pending);
}
