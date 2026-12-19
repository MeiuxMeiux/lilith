//! BETA-PL-06: the Anansi rows on the public `POST /p/commerce/cart` and
//! `POST /p/commerce/cart/coupon` (size cap + rate, `kind = "auth"`). A normal guest
//! adds a line and previews a code, an oversize body is 413 before the handler, and a
//! burst spread over one /24 (each IP under the kernel bucket) is 429 from the row.
//! Its own [[test]] binary (Cargo.toml): the rows' window runs on the process-wide
//! anansi clock, and another test's `advance` refilled it mid-burst inside `it`.
#![cfg(feature = "commerce")]

mod commerce_kit;
mod rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use serde_json::json;

const CART: &str = "/p/commerce/cart";
const COUPON: &str = "/p/commerce/cart/coupon";

fn post(url: &str, peer: &str, body: String) -> Request<Body> {
    let mut req = Request::post(url)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

#[tokio::test]
async fn a_normal_guest_works_and_oversize_is_413() {
    let r = commerce_kit::rig();
    let owner = r.owner();
    let (_, v) = commerce_kit::seed(&r, &owner, 2_500, 5).await;
    let cookie = commerce_kit::guest_cart(&r, &v, 1).await;
    let mut req = post(
        COUPON,
        "203.0.113.50",
        json!({ "code": "NOPE99" }).to_string(),
    );
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (code, _, text) = r.send(req).await;
    assert!(code != 413 && code != 429 && code < 500, "{code}: {text}");
    assert!(
        text.contains("commerce.coupon.invalid"),
        "the handler answered: {text}"
    );
    for url in [CART, COUPON] {
        let big = format!("{{\"variant\":\"{}\",\"qty\":1}}", "n".repeat(9_000));
        let (code, _, text) = r.send(post(url, "203.0.113.51", big)).await;
        assert_eq!(code, 413, "{url}: {text}");
    }
}

#[tokio::test]
async fn a_spread_burst_hits_429_on_both_routes() {
    let r = commerce_kit::rig();
    for (url, net) in [(CART, "198.51.100"), (COUPON, "192.0.2")] {
        let mut limited = None;
        for i in 1..=120 {
            let body = json!({ "variant": "nocturne-none", "qty": 1, "code": "X" }).to_string();
            let (code, res, text) = r.send(post(url, &format!("{net}.{i}"), body)).await;
            if code == 429 {
                limited = Some((i, res.headers().contains_key("retry-after")));
                break;
            }
            assert!(code < 500, "{url} peer {i}: {code} {text}");
        }
        let (i, retry) = limited.unwrap_or_else(|| panic!("{url}: no 429"));
        assert!(retry && i > 1, "{url}: first refusal at peer {i}");
    }
}
