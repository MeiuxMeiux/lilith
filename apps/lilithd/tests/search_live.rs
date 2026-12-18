//! Public search follows admin writes at once: publishing a page through the pages API
//! makes it findable with no rebuild and no publish tick; new text is findable after a
//! blocks save; back to draft or archived, it is gone again.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use pages_kit::{go, on, public, URL};
use serde_json::json;

const SEARCH: &str = "/p/content/search?q=";

async fn finds(r: &rig::Rig, word: &str) -> bool {
    let (code, body) = public(r, &format!("{SEARCH}{word}")).await;
    assert_eq!(code, 200, "search {word}: {body}");
    body.contains("Quokka lantern")
}

#[tokio::test]
async fn admin_publish_draft_and_edit_reach_public_search_at_once() {
    let (r, owner) = on();
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(lilithd::wire::now_ms);
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store, clock);
    let id = tree
        .create(None, Kind::Page, "lantern", "Quokka lantern")
        .unwrap()
        .id;
    let para = |t: &str| json!({"kind": "paragraph", "text": t});
    revs.save(&id, &[para("quokka moth")], "nocturne-editor")
        .unwrap();
    assert!(!finds(&r, "quokka").await, "a draft is never found");

    let status = format!("{URL}/{id}/status");
    let set = |to: &str| Some(json!({ "to": to }));
    let (code, v) = go(&r, &owner, "POST", &status, set("published")).await;
    assert_eq!(code, 200, "publish: {v}");
    assert!(
        finds(&r, "quokka").await,
        "published, found with no rebuild"
    );
    assert!(!finds(&r, "heron").await, "control: a word it lacks");

    let blocks = Some(
        json!({ "base_rev": 1, "blocks": [{"kind": "heading", "level": 2, "text": "quokka heron"}] }),
    );
    let (code, v) = go(&r, &owner, "PUT", &format!("{URL}/{id}/blocks"), blocks).await;
    assert_eq!(code, 200, "blocks: {v}");
    assert!(finds(&r, "heron").await, "new text found after the save");

    let (code, v) = go(&r, &owner, "POST", &status, set("draft")).await;
    assert_eq!(code, 200, "draft: {v}");
    assert!(!finds(&r, "quokka").await, "back to draft, gone");

    go(&r, &owner, "POST", &status, set("published")).await;
    assert!(finds(&r, "quokka").await, "republished");
    let (code, v) = go(&r, &owner, "POST", &status, set("archived")).await;
    assert_eq!(code, 200, "archive: {v}");
    assert!(!finds(&r, "quokka").await, "archived, gone");
}
