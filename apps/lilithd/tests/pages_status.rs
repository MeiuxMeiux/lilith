//! W7-04a status + history: restore appends a new revision (old rows untouched); publish
//! shows the page on the site; archive hides it and never deletes the node or its revs.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{count, go, on, page, para, public, save, status, URL};
use serde_json::json;

const REVS: &str = "SELECT COUNT(*) FROM content_revisions";

#[tokio::test]
async fn restore_makes_a_new_rev_and_keeps_the_old() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    save(&r, &owner, &id, 0, json!([para("first")])).await;
    save(&r, &owner, &id, 1, json!([para("second")])).await;
    let hist = format!("{URL}/{id}/history");
    let (_, before) = go(&r, &owner, "GET", &hist, None).await;
    let restore = format!("{URL}/{id}/restore");
    let (code, v) = go(&r, &owner, "POST", &restore, Some(json!({"rev": 1}))).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["rev"].as_i64(), v["restored_from"].as_i64()),
        (Some(3), Some(1))
    );
    let (_, after) = go(&r, &owner, "GET", &hist, None).await;
    let revs = after["revs"].as_array().unwrap();
    assert_eq!(revs.len(), 3, "{after}");
    assert_eq!(revs[0]["blocks"][0]["text"], "first", "newest first");
    assert_eq!(
        &revs[1..],
        before["revs"].as_array().unwrap().as_slice(),
        "old untouched"
    );
    let missing = go(&r, &owner, "POST", &restore, Some(json!({"rev": 9}))).await;
    assert_eq!(missing.0, 404);
    let audits = "SELECT COUNT(*) FROM audit_log WHERE action = 'page.restore'";
    assert_eq!(count(&r, audits), 1);
}

#[tokio::test]
async fn archive_hides_from_site_and_never_deletes() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    save(&r, &owner, &id, 0, json!([para("Nocturne lives here")])).await;
    assert_eq!(public(&r, "/about").await.0, 404, "draft is not public");
    let (code, v) = status(&r, &owner, &id, "published").await;
    assert_eq!(code, 200, "{v}");
    let (code, html) = public(&r, "/about").await;
    assert_eq!(code, 200);
    assert!(html.contains("Nocturne lives here"));
    let (code, v) = status(&r, &owner, &id, "archived").await;
    assert_eq!((code, v["status"].as_str()), (200, Some("archived")), "{v}");
    assert_eq!(public(&r, "/about").await.0, 404, "archived is hidden");
    let nodes = format!("SELECT COUNT(*) FROM content_nodes WHERE id = '{id}'");
    assert_eq!(count(&r, &nodes), 1, "node kept");
    assert_eq!(count(&r, REVS), 1, "revisions kept");
    let (_, one) = go(&r, &owner, "GET", &format!("{URL}/{id}"), None).await;
    assert_eq!(one["node"]["status"], "archived", "{one}");
    let audits = "SELECT COUNT(*) FROM audit_log WHERE action = 'page.status'";
    assert_eq!(count(&r, audits), 2);
}

#[tokio::test]
async fn scheduled_needs_a_future_time_and_bad_to_is_refused() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    let url = format!("{URL}/{id}/status");
    let past = json!({"to": "scheduled", "at_ms": 1});
    assert_eq!(go(&r, &owner, "POST", &url, Some(past)).await.0, 422);
    let soon = json!({"to": "scheduled", "at_ms": 4_102_444_800_000_i64});
    let (code, v) = go(&r, &owner, "POST", &url, Some(soon)).await;
    assert_eq!(
        (code, v["status"].as_str()),
        (200, Some("scheduled")),
        "{v}"
    );
    let bad = go(&r, &owner, "POST", &url, Some(json!({"to": "gone"}))).await;
    assert!(matches!(bad.0, 400 | 422), "{bad:?}");
}
