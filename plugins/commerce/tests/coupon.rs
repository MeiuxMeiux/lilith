//! Coupons: concurrent checkouts never pass max_uses; per-member limits, windows and
//! minimums all refuse with the one neutral code.

mod common;

use std::sync::{Arc, Barrier};

use common::shop::{cart_with, check_out, member, shop};
use common::NOW;
use lilith_pay::Money;
use lilith_plugin_commerce::{CommerceError, CouponKind, CouponSpec, Owner};

fn spec(kind: CouponKind) -> CouponSpec {
    CouponSpec {
        kind,
        min_subtotal: Money(0),
        starts_ms: NOW,
        ends_ms: None,
        max_uses: None,
        per_member_uses: None,
    }
}

#[test]
fn concurrent_redemption_honours_max_uses() {
    let (r, v) = shop(100);
    let mut s = spec(CouponKind::PctBps(1_000));
    s.max_uses = Some(3);
    let id = r.shop.add_coupon("nocturne10", &s).unwrap();
    let threads = 12;
    let carts: Vec<_> = (0..threads)
        .map(|i| {
            let o = Owner::Member(format!("nocturne-m{i}"));
            let c = cart_with(&r, &o, v, 1);
            (o, c)
        })
        .collect();
    let gate = Arc::new(Barrier::new(threads));
    let r = Arc::new(r);
    let handles: Vec<_> = carts
        .into_iter()
        .map(|(o, c)| {
            let (r, gate) = (r.clone(), gate.clone());
            std::thread::spawn(move || {
                gate.wait();
                check_out(&r, c, &o, "pickup", Some(" NOCTURNE10 "))
            })
        })
        .collect();
    let out: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let won = out.iter().filter(|x| x.is_ok()).count();
    assert_eq!(won, 3);
    assert!(out
        .iter()
        .filter_map(|x| x.as_ref().err())
        .all(|e| matches!(e, CommerceError::CouponInvalid)));
    assert_eq!(r.shop.coupon_uses(id).unwrap(), 3);
    assert_eq!(
        r.shop.level(v).unwrap().reserved,
        3,
        "losers reserved nothing"
    );
}

#[test]
fn limits_windows_and_minimums_are_neutral() {
    let (r, v) = shop(100);
    let owner = member();
    let mut s = spec(CouponKind::FixedCents(Money(500)));
    s.per_member_uses = Some(1);
    s.min_subtotal = Money(5_000);
    r.shop.add_coupon("FIVE", &s).unwrap();
    let mut late = spec(CouponKind::PctBps(500));
    late.starts_ms = NOW + 1_000;
    r.shop.add_coupon("LATER", &late).unwrap();
    assert!(
        r.shop.add_coupon("five", &s).is_err(),
        "codes are case-folded"
    );
    let neutral = |cart, code| {
        let e = check_out(&r, cart, &owner, "pickup", Some(code)).unwrap_err();
        assert!(matches!(e, CommerceError::CouponInvalid), "{code}: {e:?}");
    };
    let cart = cart_with(&r, &owner, v, 1);
    neutral(cart, "FIVE"); // 2500 < 5000
    neutral(cart, "LATER");
    r.shop.cart_set(cart, &owner, v, 2).unwrap();
    let t = check_out(&r, cart, &owner, "pickup", Some("FIVE"))
        .unwrap()
        .totals;
    assert_eq!((t.subtotal, t.discount), (Money(5_000), Money(500)));
    let again = cart_with(&r, &owner, v, 2);
    neutral(again, "FIVE"); // per-member limit
    r.advance(1_000);
    assert!(check_out(&r, again, &owner, "pickup", Some("LATER")).is_ok());
}
