#![cfg(feature = "licensing")]
//! L1-05 `POST /p/licensing/lease` through the real host with no session: a key issued by
//! an admin yields a lease that verifies offline with the public key alone; every bad key
//! gets one refusal; seats hold under concurrent calls; anansi caps size and bursts.

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use rig::{parse, Rig, Who};

const KEYS: &str = "/p/licensing/admin/keys";
const LEASE: &str = "/p/licensing/lease";

async fn up() -> (Rig, Who) {
    let r = rig::rig();
    r.booted.state.plugins.enable("licensing").unwrap();
    let owner = r.step_up(&r.owner());
    (r, owner)
}

/// Issue a key with `seats`: (human key, key id).
async fn issue(r: &Rig, owner: &Who, seats: u32) -> (String, String) {
    let body =
        format!(r#"{{"product":"Nocturne","plan":"studio","seats":{seats},"expires":4102444800}}"#);
    let (code, _, text) = r.call("POST", KEYS, Some(owner), true, Some(&body)).await;
    assert_eq!(code, 200, "{text}");
    let v = parse(&text);
    let s = |k: &str| v[k].as_str().unwrap().to_string();
    (s("key"), s("key_id"))
}

async fn lease(r: &Rig, peer: &str, key: &str, device: &str) -> (u16, serde_json::Value) {
    let body = serde_json::json!({"key": key, "device": device}).to_string();
    post(r, peer, body).await
}

async fn post(r: &Rig, peer: &str, body: String) -> (u16, serde_json::Value) {
    let mut req = Request::post(LEASE)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let (code, _, text) = r.send(req).await;
    (code, serde_json::from_str(&text).unwrap_or_default())
}

#[tokio::test]
async fn a_key_becomes_a_lease_that_verifies_offline() {
    let (r, owner) = up().await;
    let (key, id) = issue(&r, &owner, 1).await;
    let (code, v) = lease(&r, "203.0.113.70", &key.to_lowercase(), "device-a").await;
    assert_eq!(code, 200, "{v}");
    let url = "/p/licensing/admin/public-key";
    let (_, _, text) = r.call("GET", url, Some(&owner), false, None).await;
    let public = parse(&text)["public_key"].as_str().unwrap().to_string();
    let public = licensing::sign::parse_public(&public).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let signed = v["lease"].as_str().unwrap();
    let got = licensing::sign::verify(&public, "Nocturne", signed, now).unwrap();
    assert!(format!("{got:?}").contains("device-a"), "{got:?}");
    assert!(licensing::sign::verify(&public, "Other", signed, now).is_err());
    assert!(!v.to_string().contains(&key), "no key in the answer");
    let one = format!("{KEYS}/{id}");
    let (_, _, text) = r.call("GET", &one, Some(&owner), false, None).await;
    assert_eq!(parse(&text)["key"]["seats_used"], 1);
}

#[tokio::test]
async fn every_bad_key_gets_the_same_refusal() {
    let (r, owner) = up().await;
    let (key, id) = issue(&r, &owner, 1).await;
    let stop = format!("{KEYS}/{id}/revoke");
    let (code, _, _) = r.call("POST", &stop, Some(&owner), true, Some("{}")).await;
    assert_eq!(code, 200);
    let unknown = licensing::HumanKey::generate().unwrap().display();
    let typo = format!("{}*", &unknown[..28]);
    let mut seen = Vec::new();
    for k in [key.as_str(), &unknown, &typo, "", "hello"] {
        seen.push(lease(&r, "203.0.113.71", k, "device-a").await);
    }
    let want = (403, serde_json::json!({"ok": false, "error": "refused"}));
    assert!(seen.iter().all(|s| *s == want), "{seen:?}");
}

#[tokio::test]
async fn the_last_seat_goes_to_one_device() {
    let (r, owner) = up().await;
    let (key, _) = issue(&r, &owner, 1).await;
    let (a, b) = tokio::join!(
        lease(&r, "203.0.113.72", &key, "device-a"),
        lease(&r, "203.0.113.73", &key, "device-b")
    );
    let mut codes = [a.0, b.0];
    codes.sort_unstable();
    assert_eq!(codes, [200, 409], "{a:?} {b:?}");
    let full = if a.0 == 409 { &a.1 } else { &b.1 };
    assert_eq!(full["error"], "seats_full");
}

#[tokio::test]
async fn oversize_flood_and_disabled_are_refused() {
    let (r, owner) = up().await;
    let (key, _) = issue(&r, &owner, 1).await;
    let peer = "203.0.113.74";
    let big = format!("{{\"key\":\"{}\"}}", "n".repeat(2_000));
    assert_eq!(post(&r, "203.0.113.75", big).await.0, 413);
    let mut first = None;
    for i in 0..30 {
        let (code, _) = lease(&r, peer, &key, "device-a").await;
        if code == 429 {
            first = Some(i);
            break;
        }
        assert_eq!(code, 200, "call {i}");
    }
    assert!(first.is_some_and(|i| i > 0), "no 429: {first:?}");
    r.booted.state.plugins.disable("licensing").unwrap();
    let (code, _) = lease(&r, "203.0.113.76", &key, "device-a").await;
    assert_eq!(code, 404, "disabled");
}
