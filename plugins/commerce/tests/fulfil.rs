//! Fulfilment: pickup and manual shipping reach fulfilled through the order machine;
//! an unconfigured driver is a typed error, never a fake quote.

mod common;

use common::shop::{cart_with, check_out, member, shop, FLAT};
use lilith_pay::{Money, Status as Pay};
use lilith_plugin_commerce::{Action, CommerceError, Drivers, Fulfilment, ShippingManual, State};
use lilith_store::Ulid;

use std::sync::Arc;

fn paid(r: &common::Rig, driver: &str) -> Ulid {
    let (owner, v) = (member(), r.shop.product(first(r)).unwrap().variants[0].id);
    let cart = cart_with(r, &owner, v, 1);
    let o = check_out(r, cart, &owner, driver, None).unwrap().order;
    r.shop.payment(o, Pay::Authorized).unwrap();
    r.shop.payment(o, Pay::Captured).unwrap();
    assert_eq!(r.shop.act(o, Action::Pay).unwrap(), State::Paid);
    o
}

fn first(r: &common::Rig) -> Ulid {
    r.store
        .read(|t| t.one::<(Ulid,)>("SELECT id FROM commerce_products LIMIT 1", []))
        .unwrap()
        .0
}

#[test]
fn pickup_flow_reaches_fulfilled() {
    let (r, _) = shop(5);
    let d = common::shop::drivers();
    let o = paid(&r, "pickup");
    assert_eq!(r.shop.totals(o).unwrap().shipping, Money(0));
    let code = r.shop.fulfil_start(o, &d).unwrap();
    assert_eq!(code.len(), 8);
    assert_eq!(r.shop.order(o).unwrap().state(), State::Fulfilling);
    assert!(r.shop.fulfil_complete(o, &d, "WRONGCOD").is_err());
    assert_eq!(r.shop.order(o).unwrap().state(), State::Fulfilling);
    r.shop.fulfil_complete(o, &d, &code.to_lowercase()).unwrap();
    assert_eq!(r.shop.order(o).unwrap().state(), State::Fulfilled);
    let rec = r.shop.fulfilment(o).unwrap();
    assert_eq!((rec.driver.as_str(), rec.started), ("pickup", Some(code)));
    assert!(matches!(
        r.shop.fulfil_start(o, &d),
        Err(CommerceError::Illegal { .. })
    ));
}

#[test]
fn manual_shipping_flow_reaches_fulfilled() {
    let (r, _) = shop(5);
    let d = common::shop::drivers();
    let o = paid(&r, ShippingManual::SLUG);
    let t = r.shop.totals(o).unwrap();
    assert_eq!(t.shipping, Money(FLAT));
    assert_eq!(t.total, Money(2500 + 206 + FLAT));
    assert!(
        r.shop.set_tracking(o, "NOC-TRACK-1").is_err(),
        "not started"
    );
    assert_eq!(r.shop.fulfil_start(o, &d).unwrap(), "");
    assert!(
        r.shop.fulfil_complete(o, &d, "").is_err(),
        "no tracking yet"
    );
    r.shop.set_tracking(o, "NOC-TRACK-1").unwrap();
    r.shop.fulfil_complete(o, &d, "").unwrap();
    assert_eq!(r.shop.order(o).unwrap().state(), State::Fulfilled);
    let rec = r.shop.fulfilment(o).unwrap();
    assert_eq!(rec.tracking.as_deref(), Some("NOC-TRACK-1"));
}

#[test]
fn unconfigured_driver_is_a_typed_error() {
    let (r, v) = shop(5);
    let owner = member();
    let cart = cart_with(&r, &owner, v, 1);
    let bare = Drivers::new().with(Arc::new(ShippingManual::new(None)));
    let (rules, h, b) = (Default::default(), Default::default(), common::buyer());
    let c = lilith_plugin_commerce::Checkout {
        coupon: None,
        driver: ShippingManual::SLUG,
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    let e = r.shop.checkout(cart, &owner, &c, &bare).unwrap_err();
    assert!(matches!(e, CommerceError::Unconfigured(s) if s == ShippingManual::SLUG));
    assert_eq!(r.shop.level(v).unwrap().reserved, 0);
    let c = lilith_plugin_commerce::Checkout {
        driver: "pickup",
        ..c
    };
    assert!(matches!(
        r.shop.checkout(cart, &owner, &c, &bare),
        Err(CommerceError::Unconfigured(s)) if s == "pickup"
    ));
    let o = paid(&r, "pickup");
    assert!(matches!(
        r.shop.fulfil_start(o, &bare),
        Err(CommerceError::Unconfigured(_))
    ));
    assert_eq!(
        r.shop.order(o).unwrap().state(),
        State::Paid,
        "no step taken"
    );
    assert!(ShippingManual::new(Some(Money(1))).slug() == "shipping_manual");
}
