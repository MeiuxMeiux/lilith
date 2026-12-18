//! OH-33: a `subscribe` block renders nothing until the content setting
//! `subscribe.enabled` is true (default false), so a page never links to a list that is
//! not open yet. Off = absent (top level and inside columns); on = the call-to-action.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

async fn get(r: &Rig, path: &str) -> String {
    let (code, _, h) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{h}");
    h
}

async fn settings(r: &Rig, owner: &rig::Who, v: serde_json::Value) {
    let body = json!({ "settings": v }).to_string();
    let url = "/admin/api/plugins/content/settings";
    let put = r.call("PUT", url, Some(owner), true, Some(&body)).await;
    assert_eq!(put.0, 200, "{}", put.2);
}

#[tokio::test]
async fn subscribe_block_is_absent_until_the_setting_is_on() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store, clock);
    let sub = json!({"kind": "subscribe", "list": "nocturne-notes", "title": "Night notes"});
    let blocks = [
        json!({"kind": "heading", "level": 2, "text": "Nocturne before"}),
        sub.clone(),
        json!({"kind": "columns", "columns": [[sub]]}),
        json!({"kind": "heading", "level": 2, "text": "Nocturne after"}),
    ];
    let id = tree
        .create(None, Kind::Page, "join", "Nocturne")
        .unwrap()
        .id;
    revs.save(&id, &blocks, "nocturne-editor").unwrap();
    tree.publish(&id).unwrap();

    for (label, set) in [
        ("never saved", None),
        (
            "other settings",
            Some(json!({"seo": {"description": "Nocturne"}})),
        ),
        ("off", Some(json!({"subscribe": {"enabled": false}}))),
    ] {
        if let Some(s) = set {
            settings(&r, &owner, s).await;
        }
        let h = get(&r, "/join").await;
        assert!(!h.contains("li-subscribe"), "{label}: {h}");
        assert!(!h.contains("lists/subscribe"), "{label}: {h}");
        assert!(!h.contains("[This block cannot be shown]"), "{label}: {h}");
        assert!(h.contains("Nocturne before") && h.contains("Nocturne after"));
    }

    settings(&r, &owner, json!({"subscribe": {"enabled": true}})).await;
    let h = get(&r, "/join").await;
    let href = "href=\"/p/mail/lists/subscribe?list=nocturne-notes\"";
    assert_eq!(h.matches(href).count(), 2, "{h}");
    assert!(h.contains("<h2>Night notes</h2>"), "{h}");

    settings(&r, &owner, json!({"subscribe": {"enabled": false}})).await;
    assert!(
        !get(&r, "/join").await.contains("li-subscribe"),
        "off again"
    );
}
