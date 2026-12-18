//! OH-29: `nav.footer` in the content settings links published pages in the site footer,
//! including pages the header nav hides; publishing a footer-only (nav-hidden) page
//! evicts the cached pages so its link appears without a settings save.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

fn links(h: &str) -> &str {
    let Some(at) = h.find("li-site-links") else {
        return "";
    };
    &h[at..at + h[at..].find("</ul>").unwrap()]
}

async fn get(r: &Rig, path: &str) -> String {
    let (code, _, h) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{h}");
    h
}

#[tokio::test]
async fn footer_links_nav_hidden_pages_and_follow_publishing() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let page = |slug: &str, title: &str| {
        let id = tree.create(None, Kind::Page, slug, title).unwrap().id;
        let blocks = [json!({"kind": "paragraph", "text": "Hello"})];
        let revs = Revisions::new(store.clone(), clock.clone());
        revs.save(&id, &blocks, "owner").unwrap();
        id
    };
    let about = page("about", "About");
    tree.publish(&about).unwrap();
    let privacy = page("privacy", "Privacy");
    let nav = json!({"hidden": "privacy", "footer": "privacy, about, nope"});
    let body = json!({ "settings": {"nav": nav} }).to_string();
    let put = r.call(
        "PUT",
        "/admin/api/plugins/content/settings",
        Some(&owner),
        true,
        Some(&body),
    );
    assert_eq!(put.await.0, 200);

    let h = get(&r, "/about").await;
    let l = links(&h);
    assert!(l.contains("href=\"/about\">About</a>"), "{h}");
    assert!(
        !l.contains("/privacy") && !l.contains("nope"),
        "draft linked: {l}"
    );

    tree.publish(&privacy).unwrap();
    let h = get(&r, "/about").await;
    let l = links(&h);
    let (p, a) = (l.find("/privacy").expect(l), l.find("/about").unwrap());
    assert!(p < a, "footer order: {l}");
    let main = h.find("aria-label=\"Main\"").unwrap();
    let header = &h[main..main + h[main..].find("</nav>").unwrap()];
    assert!(
        !header.contains("/privacy"),
        "header nav hides it: {header}"
    );
    assert!(get(&r, "/privacy").await.contains("li-site-links"));
}
