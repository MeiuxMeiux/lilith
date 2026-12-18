//! W5-03c shared kit (`mod commerce_kit;` beside `mod rig;`): one kernel `ManualClock`
//! installed as the checkout guard's clock before any boot, commerce enabled with US
//! standard tax, a catalog seeded through the staff routes, and guest cart helpers.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_kernel::limits::ManualClock;
use lilithd::audit::ChainHook;
use serde_json::{json, Value};

use crate::rig::{self, parse, Rig, Who};

/// US standard tax in basis points.
pub const RATE: u32 = 825;
/// Past the checkout policy's `min_ms` (1.5 s).
pub const HUMAN_MS: u64 = 2_000;

/// The binary's clock (installed on first use; every later boot's guard reads it).
pub fn clock() -> &'static ManualClock {
    crate::rig::clocks::commerce()
}

/// A booted product with commerce enabled and US standard tax at [`RATE`].
pub fn rig() -> Rig {
    clock();
    let r = rig::rig();
    r.booted.state.plugins.enable("commerce").unwrap();
    let shop = lilithd::wire::commerce::shop(&r.booted.state.store);
    shop.set_tax_rate("standard", "US", RATE).unwrap();
    r
}

pub fn member(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(user)
}

pub fn count(r: &Rig, q: &str) -> i64 {
    r.booted
        .state
        .store
        .read(|c| c.one::<(i64,)>(q, []))
        .unwrap()
        .0
}

/// `POST url` as `who` with CSRF; asserts 200 and returns the JSON.
pub async fn staff(r: &Rig, who: &Who, url: &str, body: &Value) -> Value {
    let (code, _, text) = r
        .call("POST", url, Some(who), true, Some(&body.to_string()))
        .await;
    assert_eq!(code, 200, "{url}: {text}");
    parse(&text)
}

/// One active product with one variant at `cents` and `stock` units: (product, variant).
pub async fn seed(r: &Rig, owner: &Who, cents: i64, stock: u32) -> (String, String) {
    let p = json!({ "slug": "nocturne-tee", "title": "Nocturne Tee",
        "category": "apparel", "tax_group": "standard", "active": true });
    let p = staff(r, owner, "/p/commerce/admin/products", &p).await["result"]["id"].clone();
    let p = p.as_str().unwrap().to_owned();
    let v = json!({ "sku": "NOC-TEE-M", "price_cents": cents, "active": true });
    let url = format!("/p/commerce/admin/products/{p}/variants");
    let v = staff(r, owner, &url, &v).await["result"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let s = json!({ "receive": stock, "reason": "Nocturne first run" });
    staff(
        r,
        owner,
        &format!("/p/commerce/admin/variants/{v}/stock"),
        &s,
    )
    .await;
    (p, v)
}

/// `method url` carrying the guest cart `cookie` (if any) and an optional JSON body.
pub async fn guest(
    r: &Rig,
    method: &str,
    url: &str,
    cookie: Option<&str>,
    body: Option<&Value>,
) -> (u16, Value, Option<String>) {
    let mut b = Request::builder().method(method).uri(url);
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    let text = body.map(Value::to_string).unwrap_or_default();
    let (code, res, text) = r.send(b.body(Body::from(text)).unwrap()).await;
    let set = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_owned());
    let v = if text.is_empty() {
        Value::Null
    } else {
        parse(&text)
    };
    (code, v, set)
}

/// Add `qty` of `variant` as a fresh guest; returns the cart cookie pair.
pub async fn guest_cart(r: &Rig, variant: &str, qty: u32) -> String {
    let body = json!({ "variant": variant, "qty": qty });
    let (code, v, set) = guest(r, "POST", "/p/commerce/cart", None, Some(&body)).await;
    assert_eq!(code, 200, "{v}");
    let set = set.expect("cart cookie");
    assert!(
        set.starts_with("__Host-li_cart=") && set.contains("HttpOnly"),
        "{set}"
    );
    set.split(';').next().unwrap().to_owned()
}

/// A checkout body: fresh guard fields (past `min_ms`), pickup in the US, [`BUYER_EMAIL`].
pub async fn order_body(r: &Rig, cookie: Option<&str>) -> Value {
    let (code, f, _) = guest(r, "GET", "/p/commerce/checkout/form", cookie, None).await;
    assert_eq!(code, 200, "{f}");
    clock().advance(HUMAN_MS);
    let mut b = f["fields"].clone();
    b["website"] = json!("");
    b["region"] = json!("US");
    b["driver"] = json!("pickup");
    b["email"] = json!(BUYER_EMAIL);
    b
}

/// The fixture buyer's contact email.
pub const BUYER_EMAIL: &str = "buyer@nocturne.example";
