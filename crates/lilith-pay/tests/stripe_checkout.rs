//! DD-12 checkout + refunds over replayed egress fixtures (no network, no live call).
mod stripe_kit;
use lilith_pay::stripe::{encode, Item, StripeDriver, Wire, PROVIDER};
use lilith_pay::{codes, Currency, Driver, Ledger, MemLedger, Money, PaymentId, Status};
use std::sync::Arc;
use stripe_kit::{capture, config, usd, ReplayWire};

fn rig(enabled: bool, set: &str) -> (StripeDriver, Arc<MemLedger>, Arc<ReplayWire>) {
    let ledger = Arc::new(MemLedger::new());
    let wire = ReplayWire::new(set);
    let w: Arc<dyn Wire> = wire.clone();
    let d = StripeDriver::new(config(enabled), ledger.clone(), w, vec![usd()]);
    (d, ledger, wire)
}

fn items() -> Vec<Item> {
    let seat = Item {
        name: "Night run seat".into(),
        unit: Money(1500),
        qty: 2,
    };
    let snack = Item {
        name: "Snack & drink".into(),
        unit: Money(1500),
        qty: 1,
    };
    vec![seat, snack]
}

#[test]
fn checkout_sends_cents_and_idempotency_key() {
    let (d, l, w) = rig(true, "ok");
    let s = d.checkout(&items(), usd(), "night-run-7").unwrap();
    assert_eq!(s.id, "cs_test_nocturne_0001");
    assert!(s.url.starts_with("https://checkout.stripe.com/"));
    let p = l.get(&s.payment).unwrap();
    assert_eq!((p.status(), p.authorized()), (Status::Pending, Money(4500)));
    let calls = w.calls();
    assert_eq!(calls.len(), 1);
    let c = &calls[0];
    assert_eq!(c.url, "https://api.stripe.com/v1/checkout/sessions");
    assert_eq!(c.key_name, "stripe/test/secret_key");
    assert_eq!(c.idempotency_key, format!("checkout-{}", s.payment.0));
    let body = encode(&c.form);
    assert!(body.contains("line_items%5B0%5D%5Bprice_data%5D%5Bunit_amount%5D=1500"));
    assert!(body.contains("line_items%5B0%5D%5Bquantity%5D=2"));
    assert!(body.contains(
        "line_items%5B1%5D%5Bprice_data%5D%5Bproduct_data%5D%5Bname%5D=Snack%20%26%20drink"
    ));
    assert!(body.contains("%5Bcurrency%5D=usd"));
    assert_eq!(d.session(&s.payment), Some(s));
}

#[test]
fn off_by_default_makes_no_call() {
    let (d, _, w) = rig(false, "ok");
    let e = d.checkout(&items(), usd(), "night-run-7").unwrap_err();
    assert_eq!(e.code, codes::DISABLED);
    assert_eq!(
        d.refund(&PaymentId("x".into()), Money(1), usd())
            .unwrap_err()
            .code,
        codes::DISABLED
    );
    assert!(w.calls().is_empty());
}

#[test]
fn provider_error_voids_pending_and_is_typed() {
    let (d, l, _) = rig(true, "declined");
    let e = d.checkout(&items(), usd(), "night-run-7").unwrap_err();
    assert_eq!(e.code, PROVIDER);
    assert!(
        !e.detail.contains("Invalid integer"),
        "no provider text in errors"
    );
    let first = PaymentId("stripe_1".into()); // MemLedger mints `<prefix>_<n>`
    assert_eq!(l.get(&first).unwrap().status(), Status::Voided);
}

#[test]
fn partial_then_full_refund() {
    let (d, l, w) = rig(true, "ok");
    let id = d.authorize(Money(4500), usd(), "night-run-7").unwrap();
    capture(&l, &id);
    d.refund(&id, Money(1500), usd()).unwrap();
    assert_eq!(l.get(&id).unwrap().status(), Status::PartiallyRefunded);
    d.refund(&id, Money(3000), usd()).unwrap();
    let p = l.get(&id).unwrap();
    assert_eq!((p.status(), p.refunded()), (Status::Refunded, Money(4500)));
    let keys: Vec<_> = w
        .calls()
        .iter()
        .skip(1)
        .map(|c| c.idempotency_key.clone())
        .collect();
    assert_eq!(
        keys,
        [
            format!("refund-{}-0-1500", id.0),
            format!("refund-{}-1500-3000", id.0)
        ]
    );
    assert!(encode(&w.calls()[1].form).contains("payment_intent=pi_test_nocturne_0001"));
}

#[test]
fn over_refund_and_uncaptured_refused_before_any_call() {
    let (d, l, w) = rig(true, "ok");
    let id = d.authorize(Money(4500), usd(), "night-run-7").unwrap();
    assert_eq!(
        d.refund(&id, Money(100), usd()).unwrap_err().code,
        codes::ILLEGAL
    );
    capture(&l, &id);
    assert_eq!(
        d.refund(&id, Money(4501), usd()).unwrap_err().code,
        codes::OVER_REFUND
    );
    let eur = Currency::parse("EUR").unwrap();
    assert_eq!(
        d.refund(&id, Money(1), eur).unwrap_err().code,
        codes::CURRENCY_MISMATCH
    );
    assert_eq!(w.calls().len(), 1, "only the checkout call went out");
}

#[test]
fn declined_refund_records_nothing() {
    let (d, l, _) = rig(true, "ok");
    let id = d.authorize(Money(4500), usd(), "night-run-7").unwrap();
    capture(&l, &id);
    let d2 = StripeDriver::new(
        config(true),
        l.clone(),
        ReplayWire::new("declined"),
        vec![usd()],
    );
    assert_eq!(
        d2.refund(&id, Money(1500), usd()).unwrap_err().code,
        PROVIDER
    );
    assert_eq!(l.get(&id).unwrap().status(), Status::Captured);
    assert!(!d.caps().capture && d.caps().partial_refund);
}
