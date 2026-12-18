//! BETA-PL-06: the Anansi row on the public `POST /p/pricing/quote` (size cap + rate,
//! `kind = "auth"`). A normal client gets its quote, an oversize body is 413 before the
//! handler, one client's burst is 429 and a burst spread over one /24 (each IP under the
//! kernel limiter) is still 429 from the row's subnet cap.
#![cfg(feature = "pricing")]

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use rig::{parse, rig, Rig};
use serde_json::{json, Value};

const QUOTE: &str = "/p/pricing/quote";
const FIX: &str = "../../crates/lilith-pricing/tests/fixtures";

fn fixture(name: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIX)
        .join(name);
    std::fs::read_to_string(p).unwrap()
}

/// A JSON POST from TCP peer `peer`, as the connect-info service would hand it over.
fn post(url: &str, peer: &str, body: String) -> Request<Body> {
    let mut req = Request::post(url)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

/// Pricing enabled with the Nocturne book.
async fn booted() -> Rig {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("pricing").unwrap();
    let book: Value = parse(&fixture("nocturne_book.json"));
    let policy: Value = parse(&fixture("nocturne_policy.json"));
    let d = json!({ "book": book, "policy": policy }).to_string();
    let put = r.call("PUT", "/p/pricing/admin/book", Some(&owner), true, Some(&d));
    assert_eq!(put.await.0, 200);
    r
}

#[tokio::test]
async fn a_normal_client_quotes_and_oversize_is_413() {
    let r = booted().await;
    let (code, _, text) = r
        .send(post(
            QUOTE,
            "203.0.113.40",
            fixture("nocturne_request.json"),
        ))
        .await;
    assert_eq!(code, 200, "{text}");
    assert!(parse(&text)["quote"].is_object(), "{text}");
    let big = format!("{{\"lines\":[],\"pad\":\"{}\"}}", "n".repeat(17_000));
    let (code, _, text) = r.send(post(QUOTE, "203.0.113.41", big)).await;
    assert_eq!(code, 413, "{text}");
}

#[tokio::test]
async fn one_client_and_a_spread_burst_both_hit_429() {
    let r = booted().await;
    let req = fixture("nocturne_request.json");
    let mut one = None;
    for _ in 0..40 {
        let (code, res, _) = r.send(post(QUOTE, "203.0.113.42", req.clone())).await;
        if code == 429 {
            one = Some(res.headers().contains_key("retry-after"));
            break;
        }
    }
    assert_eq!(one, Some(true), "one client: 429 with Retry-After");
    let mut spread = None;
    for i in 1..=100 {
        let (code, res, text) = r
            .send(post(QUOTE, &format!("198.51.100.{i}"), req.clone()))
            .await;
        if code == 429 {
            spread = Some((i, res.headers().contains_key("retry-after")));
            break;
        }
        assert_eq!(code, 200, "peer {i}: {text}");
    }
    let (i, retry) = spread.expect("the subnet cap answers 429");
    assert!(retry && i > 1, "first refusal at peer {i}");
}
