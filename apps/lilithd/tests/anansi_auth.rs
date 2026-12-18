#![cfg(feature = "mail")]
//! W3-06c: auth POSTs behind Anansi run the size cap and rate only (`kind = "auth"`). A
//! refusal is honest (413 / 429 with Retry-After, or the handler's own 4xx), never the
//! form's fake success, and a JSON body is never scored or held.

mod anansi_kit;

use anansi_kit::{count, req};
use lilith_plugin_mail::lists::form::SUBSCRIBED_BODY;

const PEER: &str = "203.0.113.30";

fn json(method: &str, url: &str, body: &str) -> axum::http::Request<axum::body::Body> {
    let mut r = req(method, url, PEER, None, body);
    r.headers_mut()
        .insert("content-type", "application/json".parse().unwrap());
    r
}

#[tokio::test]
async fn oversize_auth_body_is_413_not_a_fake_success() {
    let r = anansi_kit::rig();
    let big = format!("{{\"code\":\"{}\"}}", "n".repeat(9000));
    let (code, _, body) = r
        .send(json("POST", "/admin/api/auth/recovery/begin", &big))
        .await;
    assert_eq!(code, 413, "{body}");
    assert_ne!(body, SUBSCRIBED_BODY);
}

#[tokio::test]
async fn bad_json_reaches_the_handler_and_is_refused_honestly() {
    let r = anansi_kit::rig();
    let (code, _, body) = r
        .send(json("POST", "/admin/api/auth/recovery/begin", "{"))
        .await;
    assert!((400..500).contains(&code), "{code}: {body}");
    assert_ne!(body, SUBSCRIBED_BODY);
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM held_submissions"),
        0,
        "never held"
    );
}

#[tokio::test]
async fn a_flood_hits_an_honest_429() {
    let r = anansi_kit::rig();
    let mut limited = None;
    for i in 0..40 {
        let (code, res, body) = r
            .send(json("POST", "/admin/api/auth/recovery/begin", "{}"))
            .await;
        assert_ne!(code, 200, "request {i}: {body}");
        assert_ne!(body, SUBSCRIBED_BODY);
        if code == 429 {
            limited = Some(res.headers().contains_key("retry-after"));
            break;
        }
    }
    assert_eq!(
        limited,
        Some(true),
        "429 with Retry-After within the burst + 10"
    );
}
