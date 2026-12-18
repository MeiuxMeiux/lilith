//! Carts and checkout: live prices, MAX_LINES, owner isolation, expiry, and every
//! refusal (rule blocker, coupon, tax, driver) leaves nothing reserved.

mod common;

use common::shop::{cart_with, check_out, drivers, member, shop, RATE};
use common::{buyer, usd, var, CART_TTL};
use lilith_pay::{rules, Money};
use lilith_plugin_commerce::{codes, Checkout, CommerceError, Owner, MAX_LINES};

#[test]
fn rule_blocker_stops_checkout_with_nothing_reserved() {
    let (r, v) = shop(5);
    let owner = member();
    let cart = cart_with(&r, &owner, v, 2);
    let mut rules = rules::Rules::default();
    rules.blocklist.buyer_ids.push("nocturne-ada".into());
    let (h, b) = (rules::History::default(), buyer());
    let c = Checkout {
        coupon: None,
        driver: "pickup",
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    match r.shop.checkout(cart, &owner, &c, &drivers()) {
        Err(CommerceError::Blocked(codes)) => assert_eq!(codes, vec![rules::codes::BLOCKED]),
        other => panic!("expected a blocker, got {other:?}"),
    }
    let l = r.shop.level(v).unwrap();
    assert_eq!((l.reserved, l.available), (0, 5), "nothing reserved");
    assert_eq!(
        r.shop.cart(cart, &owner).unwrap().lines.len(),
        1,
        "cart still open"
    );
    let placed = check_out(&r, cart, &owner, "pickup", None).unwrap();
    assert_eq!(r.shop.level(v).unwrap().reserved, 2);
    assert!(
        r.shop.cart(cart, &owner).is_err(),
        "checked-out cart is closed"
    );
    assert_eq!(r.shop.order(placed.order).unwrap().lines().len(), 1);
}

#[test]
fn other_refusals_roll_back_too() {
    let (r, v) = shop(5);
    let owner = member();
    let cart = cart_with(&r, &owner, v, 1);
    let e = check_out(&r, cart, &owner, "pickup", Some("NOPE")).unwrap_err();
    assert!(matches!(e, CommerceError::CouponInvalid));
    assert_eq!(e.to_string(), codes::COUPON_INVALID);
    let e = check_out(&r, cart, &owner, "courier", None).unwrap_err();
    assert!(matches!(e, CommerceError::Unconfigured(s) if s == "courier"));
    let p = r
        .shop
        .add_product("nocturne-mug", &common::prod("Mug"))
        .unwrap();
    let mut rev = common::prod("Mug");
    rev.tax_group = "reduced".into();
    r.shop.edit_product(p, &rev).unwrap();
    let mug = r.shop.add_variant(p, "NOC-MUG", &var("one", 1200)).unwrap();
    r.shop.receive(mug, 3, "count").unwrap();
    r.shop.cart_add(cart, &owner, mug, 1).unwrap();
    let e = check_out(&r, cart, &owner, "pickup", None).unwrap_err();
    assert!(matches!(
        e,
        CommerceError::Unknown {
            kind: "tax group",
            ..
        }
    ));
    assert_eq!(r.shop.level(v).unwrap().reserved, 0);
    assert_eq!(r.shop.level(mug).unwrap().reserved, 0);
    r.shop.set_tax_rate("reduced", "US", 0).unwrap();
    let t = check_out(&r, cart, &owner, "pickup", None).unwrap().totals;
    assert_eq!(t.subtotal, Money(3700));
    assert_eq!(
        t.tax,
        Money(206),
        "8.25% of 2500 = 206.25 -> 206; mug untaxed"
    );
}

#[test]
fn cart_recomputes_from_live_prices_and_caps_lines() {
    let (r, v) = shop(5);
    let owner = member();
    let cart = cart_with(&r, &owner, v, 2);
    assert_eq!(
        r.shop.cart_add(cart, &owner, v, 1).unwrap().subtotal,
        Money(7500)
    );
    r.shop.edit_variant(v, &var("M", 2000)).unwrap();
    let view = r.shop.cart(cart, &owner).unwrap();
    assert_eq!((view.lines[0].qty, view.subtotal), (3, Money(6000)));
    assert!(r
        .shop
        .cart_remove(cart, &owner, v)
        .unwrap()
        .lines
        .is_empty());
    let p = r
        .shop
        .add_product("nocturne-pins", &common::prod("Pins"))
        .unwrap();
    for i in 0..MAX_LINES {
        let pin = r
            .shop
            .add_variant(p, &format!("PIN-{i}"), &var("one", 100))
            .unwrap();
        r.shop.cart_add(cart, &owner, pin, 1).unwrap();
    }
    let e = r.shop.cart_add(cart, &owner, v, 1).unwrap_err();
    assert!(matches!(e, CommerceError::TooManyLines { max: MAX_LINES }));
    let _ = RATE;
}

#[test]
fn guest_carts_are_hashed_isolated_and_expire() {
    let (r, v) = shop(5);
    let guest = Owner::Guest("nocturne-guest-token-0001".into());
    let cart = cart_with(&r, &guest, v, 1);
    let stored: String = r
        .store
        .read(|t| t.one::<(String,)>("SELECT owner FROM commerce_carts", []))
        .unwrap()
        .0;
    assert!(stored.starts_with("guest:") && !stored.contains("nocturne-guest"));
    let other = Owner::Guest("nocturne-guest-token-0002".into());
    assert!(matches!(
        r.shop.cart(cart, &other),
        Err(CommerceError::Unknown { kind: "cart", .. })
    ));
    assert!(r
        .shop
        .cart_open(&Owner::Guest("short".into()), usd())
        .is_err());
    r.advance(CART_TTL);
    assert!(r.shop.cart(cart, &guest).is_err(), "expired");
    assert_ne!(
        r.shop.cart_open(&guest, usd()).unwrap(),
        cart,
        "a fresh cart"
    );
}
