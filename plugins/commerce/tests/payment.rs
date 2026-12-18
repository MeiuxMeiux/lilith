//! Payment status: set to pending on place, moved only by legal lilith_pay steps, and
//! it gates pay (captured) and refund (refunded). Stock follows the order.

mod common;

use common::{placed, rig, tee};
use lilith_pay::Status as Pay;
use lilith_plugin_commerce::{Action, CommerceError, State};

#[test]
fn happy_path_commits_stock_and_logs_every_change() {
    let r = rig();
    let (_, v) = tee(&r, 5);
    let o = placed(&r, v, 2);
    assert_eq!(r.shop.order(o).unwrap().pay(), Some(Pay::Pending));
    assert!(matches!(
        r.shop.act(o, Action::Pay),
        Err(CommerceError::PaymentGuard { .. })
    ));
    r.shop.payment(o, Pay::Authorized).unwrap();
    r.shop.payment(o, Pay::Captured).unwrap();
    assert_eq!(r.shop.act(o, Action::Pay).unwrap(), State::Paid);
    assert_eq!(r.shop.level(v).unwrap().on_hand, 3, "paid commits");
    r.shop.act(o, Action::Fulfil).unwrap();
    assert_eq!(r.shop.act(o, Action::Complete).unwrap(), State::Fulfilled);
    let ev: Vec<_> = r
        .shop
        .events(o)
        .unwrap()
        .into_iter()
        .map(|e| e.to)
        .collect();
    let want = [
        "draft",
        "placed",
        "pending",
        "authorized",
        "captured",
        "paid",
        "fulfilling",
        "fulfilled",
    ];
    assert_eq!(ev, want);
}

#[test]
fn illegal_payment_steps_are_refused() {
    let r = rig();
    let (_, v) = tee(&r, 5);
    let draft = r.shop.create_order("nocturne-ada", common::usd()).unwrap();
    assert!(
        r.shop.payment(draft, Pay::Authorized).is_err(),
        "drafts have no payment"
    );
    let o = placed(&r, v, 1);
    let e = r.shop.payment(o, Pay::Captured).unwrap_err();
    assert!(
        matches!(&e, CommerceError::Pay(p) if p.code == lilith_pay::codes::ILLEGAL),
        "{e}"
    );
    assert_eq!(r.shop.order(o).unwrap().pay(), Some(Pay::Pending));
}

#[test]
fn expired_reservation_is_retaken_on_pay_or_refused() {
    let r = rig();
    let (_, v) = tee(&r, 2);
    let o = placed(&r, v, 2);
    r.shop.payment(o, Pay::Authorized).unwrap();
    r.shop.payment(o, Pay::Captured).unwrap();
    r.advance(common::TTL);
    let other = r.shop.reserve(v, 1).unwrap();
    assert!(matches!(
        r.shop.act(o, Action::Pay),
        Err(CommerceError::Insufficient { .. })
    ));
    r.shop.release(other).unwrap();
    assert_eq!(r.shop.act(o, Action::Pay).unwrap(), State::Paid);
    assert_eq!(r.shop.level(v).unwrap().available, 0);
}

#[test]
fn cancel_releases_or_restocks_and_refund_needs_refunded_payment() {
    let r = rig();
    let (_, v) = tee(&r, 4);
    let a = placed(&r, v, 1);
    assert_eq!(r.shop.act(a, Action::Cancel).unwrap(), State::Cancelled);
    assert_eq!(
        r.shop.level(v).unwrap().available,
        4,
        "placed cancel releases"
    );
    let b = placed(&r, v, 2);
    r.shop.payment(b, Pay::Authorized).unwrap();
    r.shop.payment(b, Pay::Captured).unwrap();
    r.shop.act(b, Action::Pay).unwrap();
    assert_eq!(r.shop.act(b, Action::Cancel).unwrap(), State::RefundPending);
    assert_eq!(
        r.shop.level(v).unwrap().available,
        4,
        "paid cancel restocks"
    );
    assert!(matches!(
        r.shop.act(b, Action::Refund),
        Err(CommerceError::PaymentGuard { .. })
    ));
    r.shop.payment(b, Pay::Refunded).unwrap();
    assert_eq!(r.shop.act(b, Action::Refund).unwrap(), State::Refunded);
    assert!(matches!(
        r.shop.act(b, Action::Cancel),
        Err(CommerceError::Illegal { .. })
    ));
}
