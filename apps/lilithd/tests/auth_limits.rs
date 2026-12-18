//! SEC-A7: passkey sign-in and step-up are rate limited per client IP and per account
//! (429 `rate_limited` + Retry-After), and one issuer holds at most 16 live sign-in
//! challenges (429 `too_many_challenges`).

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use rig::{parse, rig, Rig, Who};

const BEGIN: &str = "/admin/api/auth/sign-in/begin";
const FINISH: &str = "/admin/api/auth/sign-in/finish";
const STEP: &str = "/admin/api/auth/step-up/begin";

/// POST `url` from `peer` with a JSON body, as `who` (cookie + CSRF) when given.
async fn post(
    r: &Rig,
    url: &str,
    peer: &str,
    who: Option<&Who>,
    body: &str,
) -> (u16, String, String) {
    let mut b = Request::builder()
        .method("POST")
        .uri(url)
        .header("content-type", "application/json");
    if let Some(w) = who {
        b = b
            .header("cookie", w.cookie())
            .header("x-csrf-token", &w.issued.csrf);
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let (code, res, text) = r.send(req).await;
    let retry = res
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    (code, retry, text)
}

fn error(body: &str) -> String {
    parse(body)["error"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn sign_in_begin_caps_challenges_then_rate_limits_per_ip() {
    let r = rig();
    for i in 0..16 {
        let (code, _, body) = post(&r, BEGIN, "198.51.100.7", None, "{}").await;
        assert_eq!(code, 200, "begin {i}: {body}");
    }
    let (code, retry, body) = post(&r, BEGIN, "198.51.100.7", None, "{}").await;
    assert_eq!((code, error(&body).as_str()), (429, "too_many_challenges"));
    assert_eq!(retry, "60");
    for _ in 17..20 {
        post(&r, BEGIN, "198.51.100.7", None, "{}").await;
    }
    let (code, retry, body) = post(&r, BEGIN, "198.51.100.7", None, "{}").await;
    assert_eq!((code, error(&body).as_str()), (429, "rate_limited"));
    assert!(retry.parse::<u64>().unwrap() >= 1, "Retry-After {retry:?}");
    let (code, _, body) = post(&r, BEGIN, "198.51.100.8", None, "{}").await;
    assert_eq!(code, 200, "another client is untouched: {body}");
}

#[tokio::test]
async fn sign_in_finish_is_limited_per_account_across_ips() {
    let r = rig();
    let body = r#"{"challenge":"x","credential":{"response":{"userHandle":"bm9jdHVybmU"}}}"#;
    for i in 0..20 {
        let peer = format!("198.51.100.{}", i + 10);
        let (code, _, text) = post(&r, FINISH, &peer, None, body).await;
        assert_ne!(code, 429, "try {i}: {text}");
    }
    let (code, retry, text) = post(&r, FINISH, "198.51.100.99", None, body).await;
    assert_eq!((code, error(&text).as_str()), (429, "rate_limited"));
    assert!(!retry.is_empty());
    let other = body.replace("bm9jdHVybmU", "b3RoZXI");
    let (code, _, text) = post(&r, FINISH, "198.51.100.100", None, &other).await;
    assert_ne!(code, 429, "another account is untouched: {text}");
}

#[tokio::test]
async fn step_up_begin_is_limited_per_session_user() {
    let r = rig();
    let o = r.owner();
    let mut last = (0, String::new());
    for i in 0..21 {
        let peer = format!("198.51.100.{}", i + 10);
        let (code, _, text) = post(&r, STEP, &peer, Some(&o), "{}").await;
        if i < 16 {
            assert_eq!(code, 200, "step-up begin {i}: {text}");
        }
        last = (code, error(&text));
    }
    assert_eq!((last.0, last.1.as_str()), (429, "rate_limited"));
}
