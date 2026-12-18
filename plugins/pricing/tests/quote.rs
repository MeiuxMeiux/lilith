//! W5-01b public routes: the quote matches the W5-01a crate golden for the Nocturne
//! book; MAX_LINES enforced; coupon probing is one neutral answer for unknown, expired
//! and clashing codes; the throttle answers 429 + Retry-After; the book is published
//! without the policy and revalidates by ETag.
use crate::common;

use common::{doc, fixture, rig};
use serde_json::{json, Value};

async fn seeded(burst: u32) -> common::Rig {
    let r = rig(burst);
    r.books
        .put(&doc().to_string(), "nocturne-admin", common::NOW)
        .unwrap();
    r
}

#[tokio::test]
async fn quote_matches_the_crate_golden() {
    let r = seeded(10).await;
    let (code, _, text) = r
        .call("POST", "/quote", None, &fixture("nocturne_request.json"))
        .await;
    assert_eq!(code, 200, "{text}");
    let got: Value = serde_json::from_str(&text).unwrap();
    let want: Value = serde_json::from_str(&fixture("nocturne_quote.json")).unwrap();
    assert_eq!(got["quote"], want);
    assert_eq!(got["revision"], json!(1));
}

#[tokio::test]
async fn too_many_lines_and_bad_bodies_are_typed() {
    let r = seeded(10).await;
    let line = json!({ "sku": "NOC-THEME", "qty": 1 });
    let many = json!({ "lines": vec![line; 17] }).to_string();
    let (code, _, text) = r.call("POST", "/quote", None, &many).await;
    assert_eq!(
        (code, text.as_str()),
        (422, r#"{"error":"pricing.too_many_lines"}"#)
    );
    let (code, _, text) = r
        .call("POST", "/quote", None, r#"{"lines":[],"x":1}"#)
        .await;
    assert_eq!(
        (code, text.as_str()),
        (422, r#"{"error":"pricing.decode"}"#)
    );
    let big = "x".repeat(lilith_plugin_pricing::public::MAX_BODY + 1);
    assert_eq!(r.call("POST", "/quote", None, &big).await.0, 413);
}

#[tokio::test]
async fn coupon_probing_is_neutral() {
    let r = seeded(20).await;
    let ask =
        |c: &[&str]| json!({ "lines": [{ "sku": "NOC-APP", "qty": 1 }], "coupons": c }).to_string();
    let unknown = r.call("POST", "/quote", None, &ask(&["NOPE99"])).await;
    let expired = r.call("POST", "/quote", None, &ask(&["NIGHT25"])).await;
    let clash = r
        .call("POST", "/quote", None, &ask(&["NIGHT10", "NIGHT10"]))
        .await;
    assert_eq!(unknown.0, 422);
    assert_eq!(unknown.2, r#"{"error":"coupon.invalid"}"#);
    for other in [&expired, &clash] {
        assert_eq!((other.0, &other.2), (unknown.0, &unknown.2));
        assert_eq!(other.1, unknown.1, "same headers");
    }
    let live = r.call("POST", "/quote", None, &ask(&["NIGHT10"])).await;
    assert_eq!(live.0, 200, "{}", live.2);
}

#[tokio::test]
async fn throttle_answers_429_with_retry_after() {
    let r = seeded(2).await;
    let body = fixture("nocturne_request.json");
    for _ in 0..2 {
        assert_eq!(r.call("POST", "/quote", None, &body).await.0, 200);
    }
    let (code, head, _) = r.call("POST", "/quote", None, &body).await;
    assert_eq!(code, 429);
    assert_eq!(head["retry-after"], "3");
}

#[tokio::test]
async fn book_is_published_without_policy_and_etagged() {
    let r = rig(1);
    assert_eq!(r.call("GET", "/book", None, "").await.0, 404, "no book yet");
    assert_eq!(r.call("POST", "/quote", None, "{}").await.0, 404);
    r.books
        .put(&doc().to_string(), "nocturne-admin", common::NOW)
        .unwrap();
    let (code, head, text) = r.call("GET", "/book", None, "").await;
    assert_eq!(code, 200);
    assert!(
        !text.contains("NIGHT10") && !text.contains("policy"),
        "{text}"
    );
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["book"]["items"][0]["sku"], json!("NOC-APP"));
    let tag = head["etag"].to_str().unwrap().to_string();
    assert_eq!(tag, "\"pricing-1\"");
    assert!(head["cache-control"]
        .to_str()
        .unwrap()
        .starts_with("public"));
    let req = axum::http::Request::get("/book")
        .header("if-none-match", &tag)
        .body(axum::body::Body::empty())
        .unwrap();
    let res = tower::ServiceExt::oneshot(r.app.clone(), req)
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 304);
}
