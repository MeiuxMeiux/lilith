//! W5-04c contact email guards: bad emails refuse with nothing placed; orders from
//! before the table read `None`; the table is insert-only.

mod common;

use common::shop::{cart_with, drivers, shop};
use common::{buyer, placed, Rig};
use lilith_pay::rules;
use lilith_plugin_commerce::{Checkout, CommerceError, Owner, Placed};
use lilith_store::Ulid;

const GUEST: &str = "nocturne-guest-token-0123456789abcdef";

fn go(
    r: &Rig,
    cart: Ulid,
    o: &Owner,
    email: Option<&str>,
) -> lilith_plugin_commerce::Result<Placed> {
    let (rules, h, b) = (rules::Rules::default(), rules::History::default(), buyer());
    let c = Checkout {
        coupon: None,
        driver: "pickup",
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    r.shop.checkout_with(cart, o, &c, email, &drivers())
}

#[test]
fn bad_emails_refuse_and_place_nothing() {
    let (r, v) = shop(5);
    let g = Owner::Guest(GUEST.into());
    let cart = cart_with(&r, &g, v, 1);
    let long = format!("{}@nocturne.example", "a".repeat(250));
    for bad in [
        "",
        "nocturne.example",
        "a@@nocturne.example",
        "a@b@nocturne.example",
        "@nocturne.example",
        "a@",
        "a@nocturne",
        "a b@nocturne.example",
        "a@nocturne.example\r\nBcc: x@y.z",
        "<script>@nocturne.example",
        "a\u{7}@nocturne.example",
        &long,
    ] {
        let e = go(&r, cart, &g, Some(bad)).unwrap_err();
        assert!(matches!(e, CommerceError::Invalid(_)), "{bad:?}: {e}");
    }
    assert_eq!(r.shop.level(v).unwrap().reserved, 0, "nothing reserved");
    let p = go(&r, cart, &g, Some("ok@nocturne.example")).unwrap();
    assert!(
        r.shop.order_email(p.order).unwrap().is_some(),
        "cart still open after refusals"
    );
}

#[test]
fn older_orders_read_none_and_the_table_is_insert_only() {
    let (r, v) = shop(5);
    let old = placed(&r, v, 1);
    assert_eq!(r.shop.order_email(old).unwrap(), None);
    let g = Owner::Guest(GUEST.into());
    let p = go(
        &r,
        cart_with(&r, &g, v, 1),
        &g,
        Some("buyer@nocturne.example"),
    )
    .unwrap();
    for sql in [
        "UPDATE commerce_order_emails SET email = 'x@nocturne.example'",
        "DELETE FROM commerce_order_emails WHERE email <> ''",
    ] {
        assert!(r.store.write(|t| t.execute(sql, ())).is_err(), "{sql}");
    }
    assert_eq!(
        r.shop.order_email(p.order).unwrap().as_deref(),
        Some("buyer@nocturne.example")
    );
}
