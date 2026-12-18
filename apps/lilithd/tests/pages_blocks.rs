//! W7-04a PUT blocks: stale base_rev = 409 {current}; a block that would render as the
//! placeholder = 422 {index, reason}; > 200 blocks = 422; > 256 KB = 413; saves audited.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{count, go, on, page, para, save, URL};
use serde_json::{json, Value};

#[tokio::test]
async fn stale_base_rev_is_409_with_current() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    let (code, v) = save(&r, &owner, &id, 0, json!([para("one")])).await;
    assert_eq!((code, v["rev"].as_i64()), (200, Some(1)), "{v}");
    let (code, v) = save(&r, &owner, &id, 1, json!([para("two")])).await;
    assert_eq!((code, v["rev"].as_i64()), (200, Some(2)), "{v}");
    let (code, v) = save(&r, &owner, &id, 1, json!([para("late")])).await;
    assert_eq!(code, 409, "{v}");
    assert_eq!(
        (v["error"].as_str(), v["current"].as_i64()),
        (Some("stale"), Some(2))
    );
    let (_, one) = go(&r, &owner, "GET", &format!("{URL}/{id}"), None).await;
    assert_eq!(one["rev"], 2);
    assert_eq!(one["blocks"][0]["text"], "two", "{one}");
    let audits = "SELECT COUNT(*) FROM audit_log WHERE action = 'page.blocks'";
    assert_eq!(count(&r, audits), 2);
}

#[tokio::test]
async fn malformed_block_is_422_with_index() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    let blocks = json!([para("ok"), para("ok"), {"kind": "marquee"}]);
    let (code, v) = save(&r, &owner, &id, 0, blocks).await;
    assert_eq!(code, 422, "{v}");
    assert_eq!(
        (v["index"].as_u64(), v["reason"].as_str()),
        (Some(2), Some("malformed"))
    );
    let deep = json!([{"kind": "columns", "columns": [[para("a")], [{"kind": "x"}]]}]);
    let (code, v) = save(&r, &owner, &id, 0, deep).await;
    assert_eq!(
        (code, v["reason"].as_str()),
        (422, Some("unrenderable")),
        "{v}"
    );
    let (_, one) = go(&r, &owner, "GET", &format!("{URL}/{id}"), None).await;
    assert_eq!(one["rev"], 0, "nothing saved: {one}");
}

#[tokio::test]
async fn block_count_and_body_size_are_capped() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    let many: Vec<Value> = (0..201).map(|_| para("x")).collect();
    let (code, v) = save(&r, &owner, &id, 0, Value::Array(many)).await;
    assert_eq!((code, v["error"].as_str()), (422, Some("too_many_blocks")));
    let at_cap: Vec<Value> = (0..200).map(|_| para("x")).collect();
    assert_eq!(save(&r, &owner, &id, 0, Value::Array(at_cap)).await.0, 200);
    let big = "n".repeat(300 * 1024);
    let (code, v) = save(&r, &owner, &id, 1, json!([para(&big)])).await;
    assert_eq!((code, v["error"].as_str()), (413, Some("too_large")), "{v}");
}
