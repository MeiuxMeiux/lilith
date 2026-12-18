//! W7-04a pages API perms, read live per request: member/support 403 everywhere; a
//! content.edit-only role edits but cannot change status; owner does all; no session 401;
//! writes need CSRF; content disabled = 404.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{go, on, page, para, save, status, user, URL};
use serde_json::json;

#[tokio::test]
async fn member_and_support_are_refused() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    for role in ["member", "support"] {
        let w = user(&r, &owner, role, None);
        assert_eq!(go(&r, &w, "GET", URL, None).await.0, 403, "{role} list");
        let one = format!("{URL}/{id}");
        assert_eq!(go(&r, &w, "GET", &one, None).await.0, 403, "{role} one");
        let prev = format!("{URL}/{id}/preview");
        assert_eq!(
            go(&r, &w, "GET", &prev, None).await.0,
            403,
            "{role} preview"
        );
        let new = json!({"slug": "x", "title": "X"});
        assert_eq!(go(&r, &w, "POST", URL, Some(new)).await.0, 403);
        assert_eq!(save(&r, &w, &id, 0, json!([para("a")])).await.0, 403);
        assert_eq!(status(&r, &w, &id, "published").await.0, 403);
    }
}

#[tokio::test]
async fn edit_only_role_edits_but_cannot_publish() {
    let (r, owner) = on();
    let w = user(
        &r,
        &owner,
        "writer",
        Some(&["content.view", "content.edit"]),
    );
    let id = page(&r, &w, "about").await;
    assert_eq!(save(&r, &w, &id, 0, json!([para("a")])).await.0, 200);
    let meta = format!("{URL}/{id}/meta");
    let (code, v) = go(&r, &w, "PUT", &meta, Some(json!({"title": "About"}))).await;
    assert_eq!((code, v["title"].as_str()), (200, Some("About")));
    assert_eq!(status(&r, &w, &id, "published").await.0, 403);
    let (code, v) = status(&r, &owner, &id, "published").await;
    assert_eq!(
        (code, v["status"].as_str()),
        (200, Some("published")),
        "{v}"
    );
}

#[tokio::test]
async fn editor_and_owner_list_tree_with_child_counts() {
    let (r, owner) = on();
    let ed = r.editor(&owner);
    let top = page(&r, &ed, "about").await;
    let child = json!({"parent": top, "slug": "team", "title": "Team"});
    assert_eq!(go(&r, &owner, "POST", URL, Some(child)).await.0, 201);
    let dup = json!({"slug": "about", "title": "Again"});
    assert_eq!(go(&r, &owner, "POST", URL, Some(dup)).await.0, 409);
    let (code, v) = go(&r, &owner, "GET", URL, None).await;
    assert_eq!(code, 200, "{v}");
    let row = v
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == top.as_str());
    assert_eq!(row.unwrap()["children"], 1, "{v}");
    let (_, kids) = go(&r, &ed, "GET", &format!("{URL}?parent={top}"), None).await;
    assert_eq!(kids[0]["slug"], "team", "{kids}");
}

#[tokio::test]
async fn session_csrf_and_plugin_off() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    assert_eq!(r.call("GET", URL, None, false, None).await.0, 401);
    let body = json!({"base_rev": 0, "blocks": []}).to_string();
    let url = format!("{URL}/{id}/blocks");
    let no_csrf = r.call("PUT", &url, Some(&owner), false, Some(&body)).await;
    assert_eq!(no_csrf.0, 403, "no CSRF token");
    r.booted.state.plugins.disable("content").unwrap();
    assert_eq!(go(&r, &owner, "GET", URL, None).await.0, 404);
}
