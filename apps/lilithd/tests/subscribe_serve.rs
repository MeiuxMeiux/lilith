//! OH-08: a seeded Nocturne page with a `subscribe` block serves the call-to-action: a
//! link (never an inline form) to the guarded signup page for its list, escaped text and
//! the consent note; a bad slug serves the placeholder, never a broken link. The
//! `subscribe.enabled` setting is on here (OH-33; off is `subscribe_gate.rs`).
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::rig;
use serde_json::json;

#[tokio::test]
async fn subscribe_block_serves_a_link_to_the_guarded_page() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let gate = json!({ "settings": {"subscribe": {"enabled": true}} }).to_string(); // OH-33
    let put = r.call(
        "PUT",
        "/admin/api/plugins/content/settings",
        Some(&owner),
        true,
        Some(&gate),
    );
    assert_eq!(put.await.0, 200);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store, clock);
    let page = |slug: &str, block: serde_json::Value| {
        let id = tree.create(None, Kind::Page, slug, "Nocturne").unwrap().id;
        revs.save(&id, &[block], "nocturne-editor").unwrap();
        tree.publish(&id).unwrap();
    };
    page(
        "join",
        json!({"kind": "subscribe", "list": "nocturne-notes", "title": "Night <notes>",
            "intro": "Set lists and dates.", "consent": "One confirm link first."}),
    );
    page("broken", json!({"kind": "subscribe", "list": "Bad Slug"}));

    let (code, _, h) = r.call("GET", "/join", None, false, None).await;
    assert_eq!(code, 200, "{h}");
    assert!(h.contains("class=\"li-contact li-subscribe\""), "{h}");
    let href = "href=\"/p/mail/lists/subscribe?list=nocturne-notes\"";
    assert!(h.contains(href), "{h}");
    assert!(h.contains("<h2>Night &lt;notes&gt;</h2>"), "{h}");
    assert!(h.contains("Set lists and dates.") && h.contains("One confirm link first."));
    assert!(h.contains(">Subscribe</a>"), "{h}");
    let main = &h[h.find("<main").unwrap()..h.find("</main>").unwrap()];
    assert!(
        !main.contains("<form") && !main.contains("<input"),
        "{main}"
    );

    let (code, _, h) = r.call("GET", "/broken", None, false, None).await;
    assert_eq!(code, 200, "{h}");
    assert!(h.contains("[This block cannot be shown]"), "{h}");
    assert!(!h.contains("li-subscribe-go"), "{h}");
}
