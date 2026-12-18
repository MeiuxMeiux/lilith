//! DS-49 feedback kit: the pin island mount reaches only answers the curtain let by (a staff
//! session here; a preview cookie takes the same arm). The public, the teaser and the site
//! with the curtain off never carry it, so public pages load no feedback code.
#![cfg(all(feature = "content", feature = "curtain", feature = "tickets"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::json;

const MOUNT: &str = "data-island=\"pin\"";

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

async fn page(r: &Rig, who: Option<&Who>) -> (u16, String) {
    let mut b = axum::http::Request::builder().uri("/about");
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let (code, _, body) = r.send(b.body(axum::body::Body::empty()).unwrap()).await;
    (code, body)
}

#[tokio::test]
async fn pin_mount_only_on_let_by_pages() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let editor = r.editor(&owner);
    publish(&r, "coming-soon");
    publish(&r, "about");
    for who in [None, Some(&editor)] {
        let (code, body) = page(&r, who).await;
        assert!(code == 200 && !body.contains(MOUNT), "curtain off: {body}");
    }
    let on = Some(r#"{"on": true}"#);
    let url = "/p/curtain/admin/switch";
    assert_eq!(r.call("POST", url, Some(&owner), true, on).await.0, 200);
    let (_, public) = page(&r, None).await;
    assert!(!public.contains(MOUNT), "teaser: {public}");
    let (code, staff) = page(&r, Some(&editor)).await;
    assert_eq!(code, 200);
    assert_eq!(staff.matches(MOUNT).count(), 1, "{staff}");
    assert!(staff.find(MOUNT) < staff.rfind("</body>"), "inside body");
}
