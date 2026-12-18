//! W5-04b receipts: a captured payment is due one paid receipt, a refund one refund
//! receipt; the receipt is the frozen snapshot + frozen totals in formatted cents.

mod common;

use common::shop::{cart_with, check_out, member, shop};
use common::{placed, rig, tee};
use lilith_pay::{Money, Status as Pay};
use lilith_plugin_commerce::receipt::money;
use lilith_plugin_commerce::{Action, Owner, ReceiptKind};

#[test]
fn money_is_integer_cents_as_text() {
    assert_eq!(money("USD", Money(1205)), "USD 12.05");
    assert_eq!(money("USD", Money(7)), "USD 0.07");
    assert_eq!(money("EUR", Money(0)), "EUR 0.00");
    assert_eq!(money("USD", Money(-250)), "USD -2.50");
}

#[test]
fn captured_then_refunded_is_due_one_of_each() {
    let (r, v) = shop(5);
    let cart = cart_with(&r, &member(), v, 2);
    let p = check_out(&r, cart, &member(), "shipping_manual", None).unwrap();
    assert!(
        r.shop.receipts_due(0, 50).unwrap().is_empty(),
        "pending is not due"
    );
    r.shop.payment(p.order, Pay::Authorized).unwrap();
    r.shop.payment(p.order, Pay::Captured).unwrap();
    let due = r.shop.receipts_due(0, 50).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!((due[0].order, due[0].kind), (p.order, ReceiptKind::Paid));

    let rc = r.shop.receipt(p.order, ReceiptKind::Paid).unwrap();
    let t = p.totals;
    let m = |x: Money| money("USD", x);
    assert_eq!(
        (&rc.subtotal, &rc.tax, &rc.shipping, &rc.total),
        (&m(t.subtotal), &m(t.tax), &m(t.shipping), &m(t.total))
    );
    assert_eq!(
        rc.lines,
        ["2 x Nocturne Tee (size M) [NOC-TEE-M] at USD 25.00 = USD 50.00"]
    );
    assert_eq!(rc.member(), Some("nocturne-ada"));
    assert_eq!(rc.idem_key(), format!("commerce-receipt:{}:paid", p.order));
    let vars = rc.vars();
    assert_eq!(vars["order_ref"], p.order.to_string());
    assert_eq!(vars["total"], m(t.total));

    r.shop.act(p.order, Action::Pay).unwrap();
    r.shop.payment(p.order, Pay::Refunded).unwrap();
    let after = r.shop.receipts_due(due[0].seq, 50).unwrap();
    assert_eq!(after.len(), 1, "only the refund after the cursor");
    assert_eq!(after[0].kind, ReceiptKind::Refund);
    let rf = r.shop.receipt(p.order, ReceiptKind::Refund).unwrap();
    assert_eq!(
        rf.idem_key(),
        format!("commerce-receipt:{}:refund", p.order)
    );
    assert_eq!(rf.total, rc.total, "frozen: the refund shows the same sale");
}

#[test]
fn guest_receipts_name_no_member_and_old_orders_fall_back_to_lines() {
    let (r, v) = shop(5);
    let guest = Owner::Guest("g".repeat(lilith_plugin_commerce::MIN_GUEST_TOKEN));
    let cart = cart_with(&r, &guest, v, 1);
    let p = check_out(&r, cart, &guest, "pickup", None).unwrap();
    let rc = r.shop.receipt(p.order, ReceiptKind::Paid).unwrap();
    assert_eq!(rc.member(), None, "guest buyer is a hash, not a member");
    assert!(rc.buyer.starts_with("guest:"));

    let r2 = rig();
    let (_, v2) = tee(&r2, 3);
    let o = placed(&r2, v2, 1);
    let rc = r2.shop.receipt(o, ReceiptKind::Paid).unwrap();
    assert_eq!(
        (rc.total.as_str(), rc.tax.as_str()),
        ("USD 25.00", "USD 0.00")
    );
}
