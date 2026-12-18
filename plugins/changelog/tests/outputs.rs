//! The public page and the "what's new" feed: published releases only, escaped.

use crate::common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use lilith_plugin_changelog::{routes, Changelog};
use tower::ServiceExt;

fn get(l: &Changelog, path: &str) -> (StatusCode, String, String) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = routes::router(l.clone()).oneshot(req).await.unwrap();
        let ct = res.headers()["content-type"].to_str().unwrap().to_string();
        let st = res.status();
        let b = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (st, ct, String::from_utf8(b.to_vec()).unwrap())
    })
}

#[test]
fn nothing_public_before_publish() {
    let l = common::seeded("cl-out-none");
    let (st, ct, html) = get(&l, "/");
    assert_eq!(st, StatusCode::OK);
    assert!(ct.starts_with("text/html"));
    assert!(html.contains("Nothing shipped yet."), "{html}");
    assert!(!html.contains("offline queue"));
    let feed = l.whats_new().unwrap();
    assert_eq!(feed["latest"], serde_json::Value::Null);
    assert_eq!(feed["releases"].as_array().unwrap().len(), 0);
}

#[test]
fn page_shows_published_releases_escaped() {
    let l = common::seeded("cl-out-page");
    l.publish("v0.2.0").unwrap();
    assert!(
        l.edit(common::UNDO, Some("x")).is_err(),
        "published is frozen"
    );
    let (_, _, html) = get(&l, "/");
    assert!(html.contains("v0.2.0 - 2026-03-02"), "{html}");
    assert!(html.contains("Breaking changes") && html.contains("night theme"));
    assert!(!html.contains("v0.1.0") && !html.contains("offline queue"));
    // Hostile text in an unpublished release, once published, is escaped by the skin.
    l.edit("3f5e6d7c8594", Some("<script>alert(1)</script> & more"))
        .unwrap();
    l.publish("v0.1.0").unwrap();
    let (_, _, html) = get(&l, "/");
    assert!(!html.contains("<script>"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn whats_new_feed_lists_published_newest_first() {
    let l = common::seeded("cl-out-feed");
    l.publish("v0.1.0").unwrap();
    l.publish("v0.2.0").unwrap();
    assert!(l.hide("5b7a8f9e0716", true).is_err(), "published is frozen");
    let (st, ct, body) = get(&l, "/whats-new.json");
    assert_eq!((st, ct.as_str()), (StatusCode::OK, "application/json"));
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["latest"], "v0.2.0");
    let rels = v["releases"].as_array().unwrap();
    let versions: Vec<&str> = rels
        .iter()
        .map(|r| r["version"].as_str().unwrap())
        .collect();
    assert_eq!(versions, ["v0.2.0", "v0.1.0"]);
    let first = &rels[0]["entries"][0];
    assert_eq!(first["kind"], "breaking");
    assert_eq!(first["cards"][0], "NOC-12");
    assert!(!body.contains("offline queue"), "unreleased must not leak");
}

#[test]
fn markdown_escapes_markup() {
    let l = common::seeded("cl-out-md");
    l.edit(common::SYNC, Some("[click](javascript:x) <b>"))
        .unwrap();
    let md = l.markdown(false).unwrap();
    assert!(md.contains(r"\[click\](javascript:x) \<b\>"), "{md}");
}
