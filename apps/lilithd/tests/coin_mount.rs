//! DS-88: lilithd mounts the coin plugin behind feature `coin` (off by default). Through
//! the real host: the kernel gate (session, CSRF), live RBAC, a fresh step-up on writes,
//! the scoped egress (no `coin:repoint` host registered = nothing leaves), and a kernel
//! token bucket per client IP on every `/p/coin` route (429 + Retry-After).
#![cfg(feature = "coin")]

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilithd::wire::coin::LIMIT;
use rig::{parse, Rig};

/// A show-only Nocturne coin (no token: it renders, it never repoints).
const COIN: &str = r#"{"slug":"brass","label":"Nocturne brass coin","provider":"https://coins.nocturne.example","key_id":7,"key_slug":"noct","destination":"https://nocturne.example/listen"}"#;
const TO: &str = r#"{"destination":"https://nocturne.example/tonight"}"#;
const POINT: &str = "/p/coin/admin/coins/brass/repoint";

fn up() -> Rig {
    let r = rig::rig();
    r.booted.state.plugins.enable("coin").expect("enable coin");
    r
}

/// GET `url` from client `peer`: status and Retry-After seconds (0 when absent).
async fn get_from(r: &Rig, url: &str, peer: &str) -> (u16, u64) {
    let mut req = Request::get(url).body(Body::empty()).unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let (code, res, _) = r.send(req).await;
    let retry = res
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap());
    (code, retry.map_or(0, |v| v.parse().unwrap()))
}

#[tokio::test]
async fn coin_registers_enables_and_serves_its_wired_routes() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "coin"), "not registered");
    assert!(
        !p.is_enabled("coin").unwrap(),
        "off until a product enables it"
    );
    let (code, _, _) = r.call("GET", "/p/coin/ping", None, false, None).await;
    assert_eq!(code, 404, "disabled = 404");
    p.enable("coin").unwrap();
    let (code, _, text) = r.call("GET", "/p/coin/ping", None, false, None).await;
    assert_eq!((code, text.as_str()), (200, "coin ok"));
    // Wired, not bare: the show route answers from the service.
    let (code, _, text) = r.call("GET", "/p/coin/show/none", None, false, None).await;
    assert_eq!(code, 404, "{text}");
    assert_eq!(parse(&text)["error"], "not_found");
}

#[tokio::test]
async fn host_gate_session_csrf_rbac_step_up_then_store() {
    let r = up();
    let owner = r.owner();
    let editor = r.editor(&owner);
    let set = "/p/coin/admin/coins";
    let (code, _, _) = r.call("GET", "/p/coin/admin", None, false, None).await;
    assert_eq!(code, 401, "no session");
    let (code, _, text) = r
        .call("GET", "/p/coin/admin", Some(&editor), false, None)
        .await;
    assert_eq!(
        (code, parse(&text)["error"].as_str()),
        (403, Some("forbidden"))
    );
    let (code, _, _) = r.call("POST", set, Some(&owner), false, Some(COIN)).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, _, text) = r.call("POST", set, Some(&owner), true, Some(COIN)).await;
    assert_eq!(
        (code, parse(&text)["error"].as_str()),
        (403, Some("step_up"))
    );
    let owner = r.step_up(&owner);
    let (code, _, text) = r.call("POST", set, Some(&owner), true, Some(COIN)).await;
    assert_eq!(code, 200, "{text}");
    let (code, _, text) = r.call("GET", "/p/coin/show/brass", None, false, None).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["link"], "https://coins.nocturne.example/noct");
    assert!(
        !text.contains("key_id") && !text.contains("token"),
        "{text}"
    );
    let (code, _, text) = r
        .call("GET", "/p/coin/admin", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["coins"][0]["has_token"], false);
    // Show-only: a repoint is refused before any provider call.
    let (code, _, text) = r.call("POST", POINT, Some(&owner), true, Some(TO)).await;
    assert_eq!(
        (code, parse(&text)["error"].as_str()),
        (409, Some("show_only"))
    );
}

#[tokio::test]
async fn repoint_with_a_token_reaches_no_host_and_stores_nothing() {
    let r = up();
    let owner = r.step_up(&r.owner());
    let coin = COIN.replace("\"key_id\"", "\"token\":\"coin_token\",\"key_id\"");
    let (code, _, text) = r
        .call(
            "POST",
            "/p/coin/admin/coins",
            Some(&owner),
            true,
            Some(&coin),
        )
        .await;
    assert_eq!(code, 200, "{text}");
    let (code, _, text) = r.call("POST", POINT, Some(&owner), true, Some(TO)).await;
    assert_eq!(
        (code, parse(&text)["error"].as_str()),
        (502, Some("provider"))
    );
    let (_, _, text) = r.call("GET", "/p/coin/show/brass", None, false, None).await;
    assert_eq!(
        parse(&text)["destination"],
        "https://nocturne.example/listen"
    );
}

#[tokio::test]
async fn every_coin_route_is_rate_limited_per_client() {
    let r = up();
    for i in 0..LIMIT.burst {
        let (code, _) = get_from(&r, "/p/coin/show/none", "198.51.100.9").await;
        assert_eq!(code, 404, "call {i} within the burst");
    }
    let (code, retry) = get_from(&r, "/p/coin/show/none", "198.51.100.9").await;
    assert_eq!(code, 429, "over the burst");
    assert!(retry >= 1, "retry-after {retry}");
    let (code, _) = get_from(&r, "/p/coin/ping", "198.51.100.9").await;
    assert_eq!(code, 429, "the bucket covers every coin route");
    let (code, _) = get_from(&r, "/p/coin/show/none", "203.0.113.4").await;
    assert_eq!(code, 404, "another client has its own bucket");
}
