//! Cart/checkout helpers: a taxed "Nocturne" shop with both drivers configured.

use std::sync::Arc;

use lilith_pay::{rules, Money};
use lilith_plugin_commerce::{Checkout, Drivers, Owner, Pickup, Placed, ShippingManual};
use lilith_store::Ulid;

use super::{buyer, rig, tee, usd, Rig};

/// Flat manual-shipping rate from "settings".
pub const FLAT: i64 = 600;
/// standard@US.
pub const RATE: u32 = 825;

pub fn drivers() -> Drivers {
    Drivers::new()
        .with(Arc::new(Pickup))
        .with(Arc::new(ShippingManual::new(Some(Money(FLAT)))))
}

pub fn member() -> Owner {
    Owner::Member("nocturne-ada".into())
}

/// A rig with the tee in stock and `standard` taxed in US.
pub fn shop(stock: u32) -> (Rig, Ulid) {
    let r = rig();
    let (_, v) = tee(&r, stock);
    r.shop.set_tax_rate("standard", "US", RATE).unwrap();
    (r, v)
}

/// The member's cart holding `qty` tees.
pub fn cart_with(r: &Rig, owner: &Owner, v: Ulid, qty: u32) -> Ulid {
    let c = r.shop.cart_open(owner, usd()).unwrap();
    r.shop.cart_add(c, owner, v, qty).unwrap();
    c
}

/// Check out under empty rules with `driver` and an optional coupon.
pub fn check_out(
    r: &Rig,
    cart: Ulid,
    owner: &Owner,
    driver: &str,
    coupon: Option<&str>,
) -> lilith_plugin_commerce::Result<Placed> {
    let (rules, h, b) = (rules::Rules::default(), rules::History::default(), buyer());
    let c = Checkout {
        coupon,
        driver,
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    r.shop.checkout(cart, owner, &c, &drivers())
}
