//! Shop helpers for the route tests: a guest caller, a guest cart and a checkout body.

use serde_json::{json, Value};

use super::{As, Web};

pub fn guest(cookie: &str) -> As<'_> {
    As {
        cookie: Some(cookie),
        ..As::default()
    }
}

/// Add `qty` of `v` as a fresh guest; returns the cookie header value.
pub async fn guest_cart(w: &Web, v: &str, qty: u32) -> String {
    let body = json!({ "variant": v, "qty": qty });
    let (code, _, head) = w.call("POST", "/cart", As::default(), Some(body)).await;
    assert_eq!(code, 200);
    let set = head.get("set-cookie").unwrap().to_str().unwrap();
    assert!(set.starts_with("__Host-li_cart=") && set.contains("HttpOnly"));
    set.split(';').next().unwrap().to_owned()
}

/// The fixture buyer's contact email (guests must send one).
pub const BUYER_EMAIL: &str = "buyer@nocturne.example";

pub fn order_body(driver: &str, coupon: Option<&str>) -> Value {
    json!({ "region": "US", "driver": driver, "coupon": coupon, "email": BUYER_EMAIL,
            "_t": "t0", "_n": "n0", "website": "" })
}
