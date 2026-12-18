//! OH-06: a `post_list` block on a served page lists the area's published posts (drafts
//! never), pages with real `?page=n` links, and a post page carries its header (date,
//! tags), footer (share card, prev/next) and Article JSON-LD. Nocturne fixtures only.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

async fn get(r: &Rig, path: &str) -> (u16, String) {
    let (code, _, h) = r.call("GET", path, None, false, None).await;
    (code, h)
}

#[tokio::test]
async fn updates_list_pages_and_post_chrome() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let store = r.booted.state.store.clone();
    static T: AtomicI64 = AtomicI64::new(1_763_600_000_000);
    let clock: lilith_plugin_content::Clock = Arc::new(|| T.fetch_add(60_000, Ordering::Relaxed));
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store.clone(), clock.clone());
    let node = |parent: Option<&str>, kind, slug: &str, title: &str, blocks: &[_]| {
        let id = tree.create(parent, kind, slug, title).unwrap().id;
        revs.save(&id, blocks, "nocturne-editor").unwrap();
        id
    };
    let list = [json!({"kind": "post_list", "area": "updates", "page_size": 2})];
    let area = node(None, Kind::Area, "updates", "Updates", &list);
    tree.publish(&area).unwrap();
    let text = |t: &str| [json!({"kind": "paragraph", "text": t})];
    for (slug, title) in [
        ("dusk", "Dusk set"),
        ("moth", "Moth hour"),
        ("lantern", "Lantern walk"),
    ] {
        let id = node(Some(&area), Kind::Post, slug, title, &text("Night notes."));
        tree.publish(&id).unwrap();
    }
    node(
        Some(&area),
        Kind::Post,
        "secret",
        "Draft secret",
        &text("zebra"),
    );

    let (code, h) = get(&r, "/updates").await;
    assert_eq!(code, 200, "{h}");
    assert!(h.contains("li-post-card"), "{h}");
    assert!(h.contains("Lantern walk") && h.contains("Moth hour"), "{h}");
    assert!(!h.contains("Dusk set"), "page 1 holds two: {h}");
    assert!(h.contains("href=\"/updates?page=2\""), "{h}");
    assert!(!h.contains("Draft secret"), "draft listed: {h}");

    let (code, h2) = get(&r, "/updates?page=2").await;
    assert_eq!(code, 200, "{h2}");
    assert!(
        h2.contains("Dusk set") && !h2.contains("Lantern walk"),
        "{h2}"
    );
    let (_, again) = get(&r, "/updates").await;
    assert!(again.contains("Lantern walk"), "page cache mixed pages");

    let (code, p) = get(&r, "/updates/moth").await;
    assert_eq!(code, 200, "{p}");
    assert!(p.contains("li-post-head") && p.contains("<time"), "{p}");
    assert!(
        p.contains("li-post-foot") || p.contains("li-post-prev"),
        "{p}"
    );
    assert!(
        p.contains("/updates/dusk") && p.contains("/updates/lantern"),
        "{p}"
    );
    assert!(p.contains("\"@type\":\"Article\""), "{p}");
    assert!(!p.contains("Draft secret"), "{p}");

    assert_eq!(get(&r, "/updates/secret").await.0, 404);

    let id = node(Some(&area), Kind::Post, "owl", "Owl light", &text("New."));
    tree.publish(&id).unwrap();
    let (_, h) = get(&r, "/updates").await;
    assert!(
        h.contains("Owl light"),
        "a new post shows without a page edit: {h}"
    );
}
