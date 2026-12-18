//! W5-04b member receipts: a signed-in member checks out giving a contact email, staff
//! capture the payment, and exactly one QUEUED transactional receipt lands in the mail
//! outbox, addressed (sealed) to that email, carrying the frozen totals as formatted cents. An
//! order with no frozen email (placed through the library, as before W5-04c) gets one
//! HELD row; the order is still captured. Nothing drains here (no egress).
#![cfg(all(feature = "commerce", feature = "mail"))]

mod commerce_kit;
use crate::rig;

use commerce_kit::{count, member, order_body, rig, seed, staff, RATE};
use lilith_pay::{rules, Currency};
use lilith_plugin_commerce::{Checkout, Drivers, Owner, Pickup};
use lilith_store::Ulid;
use rig::{parse, Rig, Who};
use serde_json::json;
use std::sync::Arc;

type Row = (String, String, String, String);

fn outbox(r: &Rig) -> Vec<Row> {
    let q = "SELECT idem_key, status || '/' || stream, (to_sealed IS NOT NULL) || '|' || \
             coalesce(last_error, ''), text_body FROM mail_outbox ORDER BY id";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

/// Staff move `id`'s payment to captured.
async fn capture(r: &Rig, owner: &Who, id: &str) {
    let up = r.step_up(owner);
    let pay = format!("/p/commerce/admin/orders/{id}/payment");
    for to in ["authorized", "captured"] {
        staff(r, &up, &pay, &json!({ "to": to })).await;
    }
}

/// A member orders one tee at 1200 cents via the route giving `email`; staff capture it.
async fn member_paid(r: &Rig, email: &str) -> String {
    r.booted.state.plugins.enable("mail").unwrap();
    let owner = r.owner();
    let (_, v) = seed(r, &owner, 1200, 3).await;
    let ada = member(r, &owner, "Nocturne Ada", "member");
    let cart = json!({ "variant": v, "qty": 1 }).to_string();
    let (code, _, text) = r
        .call("POST", "/p/commerce/cart", Some(&ada), true, Some(&cart))
        .await;
    assert_eq!(code, 200, "{text}");
    let mut b = order_body(r, None).await;
    b["email"] = json!(email);
    let b = b.to_string();
    let url = "/p/commerce/checkout";
    let (code, _, text) = r.call("POST", url, Some(&ada), true, Some(&b)).await;
    assert_eq!(code, 200, "{text}");
    let id = parse(&text)["order"].as_str().unwrap().to_owned();
    capture(r, &owner, &id).await;
    id
}

/// A library checkout with no email (the route now always freezes one).
fn library_order(r: &Rig, variant: &str) -> String {
    let shop = lilithd::wire::commerce::shop(&r.booted.state.store);
    let o = Owner::Member("nocturne-bo".into());
    let cart = shop.cart_open(&o, Currency::parse("USD").unwrap()).unwrap();
    shop.cart_add(cart, &o, variant.parse::<Ulid>().unwrap(), 1)
        .unwrap();
    let (rules, h) = (rules::Rules::default(), rules::History::default());
    let b = rules::Buyer {
        id: Some("nocturne-bo".into()),
        region: "US".into(),
        ..Default::default()
    };
    let c = Checkout {
        coupon: None,
        driver: "pickup",
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    let d = Drivers::new().with(Arc::new(Pickup));
    shop.checkout(cart, &o, &c, &d).unwrap().order.to_string()
}

#[tokio::test]
async fn member_paid_queues_one_receipt_with_frozen_totals() {
    let r = rig();
    let id = member_paid(&r, "ada@nocturne.test").await;
    let rows = outbox(&r);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (key, how, to, body) = &rows[0];
    assert_eq!(key, &format!("commerce-receipt:{id}:paid"));
    assert_eq!(how, "queued/transactional");
    assert_eq!(to, "1|", "recipient written sealed only");
    let shop = lilithd::wire::commerce::shop(&r.booted.state.store);
    let frozen = shop.order_email(id.parse::<Ulid>().unwrap()).unwrap();
    assert_eq!(
        frozen.as_deref(),
        Some("ada@nocturne.test"),
        "the relay's source"
    );

    // 1200 cents at RATE bp tax: integer rounding gives 99 cents, total 1299.
    assert_eq!(1200 * i64::from(RATE) / 10_000, 99);
    for want in ["USD 12.00", "USD 0.99", "USD 12.99", id.as_str()] {
        assert!(body.contains(want), "missing {want}: {body}");
    }
    let t = format!(
        "SELECT subtotal + tax + shipping - discount FROM commerce_order_totals \
         WHERE order_id = '{id}'"
    );
    assert_eq!(count(&r, &t), 1299, "frozen totals match the receipt");
}

#[tokio::test]
async fn no_frozen_email_holds_the_row_and_the_order_is_captured() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let owner = r.owner();
    let (_, v) = seed(&r, &owner, 1200, 3).await;
    let id = library_order(&r, &v);
    capture(&r, &owner, &id).await;
    let rows = outbox(&r);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1, "held/transactional");
    assert!(rows[0].2.ends_with("|no email on order"), "{rows:?}");
    let q = format!(
        "SELECT COUNT(*) FROM commerce_orders WHERE id = '{id}' AND pay_status = 'captured'"
    );
    assert_eq!(count(&r, &q), 1, "order unaffected");
}
