//! OH-10 (post list): a post that is not live never leaks to a visitor. A draft, a post
//! scheduled ahead and a post pulled back to draft after it was live stay out of the
//! list page, the site and area feeds, both sitemaps, llms.txt, public search and tag
//! pages, and their own URL is a 404. A published post is the control on every surface.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use pages_kit::{go, on, public, URL};
use serde_json::json;

const SURFACES: [&str; 13] = [
    "/updates",
    "/updates?tag=night",
    "/sitemap.xml",
    "/rss.xml",
    "/llms.txt",
    "/p/content/sitemap.xml",
    "/p/content/rss.xml",
    "/p/content/atom.xml",
    "/p/content/feed.json",
    "/p/content/area/updates/rss.xml",
    "/p/content/area/updates/feed.json",
    "/p/content/tag/night",
    "/p/content/search?q=zebra",
];

/// (slug, title) of each hidden post; titles and bodies carry the canary.
const HIDDEN: [(&str, &str); 3] = [
    ("draft-zebra", "Zebra draft"),
    ("ahead-zebra", "Zebra ahead"),
    ("pulled-zebra", "Zebra pulled"),
];

#[tokio::test]
async fn drafts_scheduled_and_pulled_posts_never_reach_a_visitor() {
    let (r, owner) = on();
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(lilithd::wire::now_ms);
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store, clock);
    let node = |parent: Option<&str>, kind, slug: &str, title: &str, text: &str| {
        let id = tree.create(parent, kind, slug, title).unwrap().id;
        let block = json!({"kind": "paragraph", "text": text});
        revs.save(&id, &[block], "nocturne-editor").unwrap();
        id
    };
    let list = json!({"kind": "post_list", "area": "updates"});
    let area = tree
        .create(None, Kind::Area, "updates", "Updates")
        .unwrap()
        .id;
    revs.save(&area, &[list], "nocturne-editor").unwrap();
    tree.publish(&area).unwrap();

    let live = node(
        Some(&area),
        Kind::Post,
        "lantern",
        "Lantern zebra",
        "zebra lantern",
    );
    tree.publish(&live).unwrap();
    let mut hidden = Vec::new();
    for (slug, title) in HIDDEN {
        hidden.push(node(Some(&area), Kind::Post, slug, title, "zebra secret"));
    }
    tree.schedule(&hidden[1], lilithd::wire::now_ms() + 86_400_000)
        .unwrap();
    tree.publish(&hidden[2]).unwrap();
    // Warm every surface while the third one is live, so a stale cache would show it.
    let (_, warm) = public(&r, "/updates").await;
    assert!(warm.contains("Zebra pulled"), "control: live once: {warm}");
    // Index while it is live: public search must re-check visibility, not trust the index.
    let up = r.step_up(&owner);
    let (code, v) = go(&r, &up, "POST", "/admin/api/search/rebuild", None).await;
    assert_eq!(code, 200, "rebuild: {v}");
    for path in SURFACES {
        public(&r, path).await;
    }
    tree.to_draft(&hidden[2]).unwrap();

    for id in std::iter::once(&live).chain(&hidden) {
        let url = format!("{URL}/{id}/post");
        let (code, v) = go(&r, &owner, "PUT", &url, Some(json!({"tags": ["night"]}))).await;
        assert_eq!(code, 200, "tag {id}: {v}");
    }

    for path in SURFACES {
        let (code, body) = public(&r, path).await;
        assert_eq!(code, 200, "{path}: {body}");
        assert!(
            body.contains("lantern") || body.contains("Lantern"),
            "{path}: the live control is missing, so the probe proves nothing: {body}"
        );
        for (slug, title) in HIDDEN {
            assert!(!body.contains(slug), "{path} leaks {slug}: {body}");
            assert!(!body.contains(title), "{path} leaks {title}: {body}");
        }
        assert!(
            !body.contains("zebra secret"),
            "{path} leaks a body: {body}"
        );
    }
    for (slug, _) in HIDDEN {
        let (code, _) = public(&r, &format!("/updates/{slug}")).await;
        assert_eq!(code, 404, "/updates/{slug}");
    }
    assert_eq!(public(&r, "/updates/lantern").await.0, 200);
}
