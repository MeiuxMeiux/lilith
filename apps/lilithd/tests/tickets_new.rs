//! W7-05b `POST /p/tickets/new` on the booted app: anonymous needs a passing bot check,
//! a member needs CSRF (header or field), the client bucket answers 429, caps and image
//! refusals are 422/413, a pass answers 201 {number} and nothing else.
#![cfg(feature = "tickets")]

use crate::tickets_kit;

use lilith_plugin_tickets::web::MAX_PARTS;
use lilithd::wire::tickets_gate::tickets::PUBLIC_LIMIT;
use serde_json::json;
use tickets_kit::{anon, bot_fields, post, report, rig, user, with, PNG};

#[tokio::test]
async fn anonymous_without_bot_fields_is_403_bot_and_with_them_201() {
    let (r, _) = rig();
    let (code, v) = post(&r, None, false, &report("bug")).await;
    assert_eq!((code, v.clone()), (403, json!({ "error": "bot" })), "{v}");
    let (code, v) = anon(&r, with(report("bug"), "shot", PNG)).await;
    assert_eq!(code, 201, "{v}");
    let keys: Vec<_> = v.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["number"], "reply carries the number only: {v}");
}

#[tokio::test]
async fn honeypot_filled_is_refused() {
    let (r, _) = rig();
    let mut f = bot_fields(&r).await;
    f.retain(|(k, _)| k != "website");
    f.push(("website".into(), b"https://spam.example".to_vec()));
    f.extend(report("idea"));
    assert_eq!(post(&r, None, false, &f).await.0, 403);
}

#[tokio::test]
async fn member_needs_csrf_header_or_field() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let (code, v) = post(&r, Some(&m), false, &report("question")).await;
    assert_eq!((code, v["error"].clone()), (403, json!("csrf")), "{v}");
    let (code, v) = post(&r, Some(&m), true, &report("question")).await;
    assert_eq!(code, 201, "header: {v}");
    let field = with(report("question"), "csrf", m.issued.csrf.as_bytes());
    let (code, v) = post(&r, Some(&m), false, &field).await;
    assert_eq!(code, 201, "field: {v}");
}

#[tokio::test]
async fn the_client_bucket_answers_429_slow_down() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    for i in 0..PUBLIC_LIMIT.burst {
        let (code, v) = post(&r, Some(&m), true, &report("bug")).await;
        assert_eq!(code, 201, "post {i}: {v}");
    }
    let (code, v) = post(&r, Some(&m), true, &report("bug")).await;
    assert_eq!((code, v["error"].clone()), (429, json!("slow_down")), "{v}");
}

#[tokio::test]
async fn caps_and_image_refusals() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let send = |parts: Vec<(String, Vec<u8>)>| {
        let (r, m) = (&r, &m);
        async move { post(r, Some(m), true, &parts).await }
    };
    let (code, v) = send(report("rant")).await;
    assert_eq!((code, v["error"].clone()), (422, json!("bad_kind")), "{v}");
    let (code, v) = send(with(report("bug"), "shot", b"GIF89a not an image")).await;
    assert_eq!((code, v["error"].clone()), (422, json!("bad_image")), "{v}");
    let mut four = report("bug");
    for _ in 0..4 {
        four = with(four, "shot", PNG);
    }
    let (code, v) = send(four).await;
    assert_eq!(
        (code, v["error"].clone()),
        (422, json!("too_many_shots")),
        "{v}"
    );
}

#[tokio::test]
async fn long_title_and_foreign_page_url_are_422() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let mut long = report("bug");
    long.retain(|(k, _)| k != "title");
    long = with(long, "title", "N".repeat(10_000).as_bytes());
    let (code, v) = post(&r, Some(&m), true, &long).await;
    assert_eq!((code, v["error"].clone()), (422, json!("too_long")), "{v}");
    let foreign = with(report("bug"), "page_url", b"https://elsewhere.example/x");
    let (code, v) = post(&r, Some(&m), true, &foreign).await;
    assert_eq!((code, v["error"].clone()), (422, json!("bad_url")), "{v}");
}

#[tokio::test]
async fn real_multipart_part_cap_and_byte_caps_before_utf8() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let mut many = report("bug");
    while many.len() <= MAX_PARTS {
        let name = format!("x{}", many.len());
        many = with(many, &name, b"1");
    }
    let (code, v) = post(&r, Some(&m), true, &many).await;
    assert_eq!(
        (code, v["error"].clone()),
        (400, json!("bad_form")),
        "MAX_PARTS + 1: {v}"
    );
    let bad = with(report("bug"), "body", &vec![0xff; 32_001]);
    let (code, v) = post(&r, Some(&m), true, &bad).await;
    let got = (code, v["error"].clone(), v["field"].clone());
    assert_eq!(
        got,
        (422, json!("too_long"), json!("body")),
        "sized before UTF-8: {v}"
    );
}
