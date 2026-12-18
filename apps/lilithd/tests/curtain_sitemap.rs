//! OH-29: the curtain's teaser page is never a page of the open site, so while the
//! curtain plugin is enabled (switch off) /sitemap.xml, /rss.xml and /llms.txt leave it
//! out; with the plugin disabled it is an ordinary page again.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

fn publish(r: &Rig, slug: &str) {
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, slug, slug).unwrap().id;
    let blocks = [json!({"kind": "heading", "level": 2, "text": "Nocturne"})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

async fn body(r: &Rig, path: &str) -> String {
    let (code, _, text) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{path}");
    text
}

#[tokio::test]
async fn teaser_page_stays_out_of_the_sitemap_while_curtain_is_enabled() {
    let r = rig();
    let plugins = &r.booted.state.plugins;
    for id in ["content", "curtain"] {
        if !plugins.is_enabled(id).unwrap() {
            plugins.enable(id).unwrap();
        }
    }
    publish(&r, "about");
    publish(&r, "coming-soon");
    let map = body(&r, "/sitemap.xml").await;
    assert!(map.contains("/about</loc>"), "{map}");
    assert!(!map.contains("coming-soon"), "teaser listed: {map}");
    assert!(!body(&r, "/llms.txt").await.contains("coming-soon"));

    plugins.disable("curtain").unwrap();
    let map = body(&r, "/sitemap.xml").await;
    assert!(
        map.contains("/coming-soon</loc>"),
        "plugin off: a plain page: {map}"
    );
}
