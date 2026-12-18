//! OH-42 new post from admin: POST /admin/api/pages takes `kind` "page" (default, old bodies
//! unchanged) | "post"; anything else 422 `bad_kind`; the audit row names the kind. A post
//! made here, published under the updates page, shows in that page's `post_list`.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{count, go, on, page, save, status, user, URL};
use serde_json::{json, Value};

async fn new(r: &rig::Rig, w: &rig::Who, body: Value) -> (u16, Value) {
    go(r, w, "POST", URL, Some(body)).await
}

#[tokio::test]
async fn kind_defaults_to_page_and_post_is_made() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    let (_, v) = go(&r, &owner, "GET", &format!("{URL}/{id}"), None).await;
    assert_eq!(v["node"]["kind"], "page", "{v}");

    let body = json!({"slug": "moth-hour", "title": "Moth hour", "kind": "post"});
    let (code, v) = new(&r, &owner, body).await;
    assert_eq!(code, 201, "{v}");
    assert_eq!(v["kind"], "post", "{v}");
    let pid = v["id"].as_str().unwrap();
    let (_, v) = go(&r, &owner, "GET", &format!("{URL}/{pid}"), None).await;
    assert_eq!(
        (&v["node"]["kind"], &v["node"]["status"]),
        (&json!("post"), &json!("draft"))
    );
    let (code, _) = go(&r, &owner, "GET", &format!("{URL}/{pid}/post"), None).await;
    assert_eq!(code, 200);
    let sql = "SELECT COUNT(*) FROM audit_log WHERE action = 'page.create' \
               AND data LIKE '%\"kind\":\"post\"%'";
    assert_eq!(count(&r, sql), 1);
}

#[tokio::test]
async fn bad_kind_is_422_and_member_is_403() {
    let (r, owner) = on();
    for k in ["area", "section", "Post", ""] {
        let body = json!({"slug": "x", "title": "X", "kind": k});
        let (code, v) = new(&r, &owner, body).await;
        assert_eq!((code, &v["error"]), (422, &json!("bad_kind")), "{k}: {v}");
    }
    let m = user(&r, &owner, "member", None);
    let body = json!({"slug": "y", "title": "Y", "kind": "post"});
    assert_eq!(new(&r, &m, body).await.0, 403);
}

#[tokio::test]
async fn published_post_lists_on_its_updates_page() {
    let (r, owner) = on();
    let area = page(&r, &owner, "updates").await;
    let list = json!([{"kind": "post_list", "area": "updates", "page_size": 5}]);
    assert_eq!(save(&r, &owner, &area, 0, list).await.0, 200);
    assert_eq!(status(&r, &owner, &area, "published").await.0, 200);
    let body = json!({"parent": area, "slug": "lantern", "title": "Lantern walk", "kind": "post"});
    let (code, v) = new(&r, &owner, body).await;
    assert_eq!(code, 201, "{v}");
    let pid = v["id"].as_str().unwrap().to_string();
    let text = json!([kit::para("Nocturne notes.")]);
    assert_eq!(save(&r, &owner, &pid, 0, text).await.0, 200);
    assert_eq!(status(&r, &owner, &pid, "published").await.0, 200);
    let (code, h) = kit::public(&r, "/updates").await;
    assert_eq!(code, 200, "{h}");
    assert!(h.contains("Lantern walk"), "{h}");
}
