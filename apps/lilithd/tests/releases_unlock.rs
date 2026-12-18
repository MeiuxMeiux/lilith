//! R1/R6 (SECURITY-REVIEW-2): refused codes are charged per client, not process-wide:
//! 31 bad codes from client A do not stop client B unlocking with a good code; good
//! codes cost nothing; grant mints are hard-capped per hour (429 + Retry-After, no row).
#![cfg(feature = "releases")]

mod releases_kit;
mod rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use releases_kit::{call, rig};
use serde_json::json;

async fn unlock(r: &rig::Rig, ip: &str, code: &str) -> u16 {
    unlock_full(r, ip, code).await.0
}

async fn unlock_full(r: &rig::Rig, ip: &str, code: &str) -> (u16, Option<String>) {
    let mut req = Request::builder()
        .method("POST")
        .uri("/p/releases/unlock")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!("code={code}")))
        .unwrap();
    let peer: SocketAddr = format!("{ip}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    let (status, res, _) = r.send(req).await;
    let retry = res.headers().get("retry-after");
    (status, retry.map(|v| v.to_str().unwrap().to_string()))
}

#[tokio::test]
async fn bad_codes_from_one_client_do_not_lock_out_another() {
    let (r, owner) = rig();
    let label = Some(json!({ "label": "tester" }));
    let (code, v) = call(&r, "POST", "/admin/api/releases/codes", &owner, label).await;
    assert_eq!(code, 200, "{v}");
    let good = v["code"].as_str().unwrap().to_string();
    let mut answers = Vec::new();
    for _ in 0..31 {
        answers.push(unlock(&r, "203.0.113.7", "WRONG-CODE").await);
    }
    assert_eq!(answers[0], 403, "a bad code is refused");
    assert_eq!(*answers.last().unwrap(), 429, "client A is throttled");
    assert_eq!(
        unlock(&r, "198.51.100.9", &good).await,
        200,
        "client B unlocks"
    );
}

async fn good_code(r: &rig::Rig, owner: &rig::Who) -> String {
    let label = Some(json!({ "label": "tester" }));
    let (code, v) = call(r, "POST", "/admin/api/releases/codes", owner, label).await;
    assert_eq!(code, 200, "{v}");
    v["code"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn good_codes_are_not_charged_and_the_grant_cap_is_hard() {
    let (r, owner) = rig();
    let good = good_code(&r, &owner).await;
    for i in 0..100 {
        assert_eq!(unlock(&r, "203.0.113.7", &good).await, 200, "unlock {i}");
    }
    let cap = lilith_plugin_releases::GRANTS_PER_HOUR;
    for i in 100..cap {
        assert_eq!(unlock(&r, "198.51.100.9", &good).await, 200, "unlock {i}");
    }
    let q = "SELECT count(*) FROM releases_grants";
    let st = &r.booted.state.store;
    let rows = || st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0;
    assert_eq!(rows(), i64::from(cap));
    let (status, retry) = unlock_full(&r, "192.0.2.4", &good).await;
    assert_eq!(status, 429, "global cap reached");
    let secs: u64 = retry.expect("Retry-After").parse().unwrap();
    assert!((1..=3600).contains(&secs), "{secs}");
    assert_eq!(rows(), i64::from(cap), "no new grants row");
}
