//! UI review 2026-12-15 #3/#5/#6: under the curtain the teaser wears bare chrome (no main
//! nav, Menu sheet, footer page links or report link: each would lead back to the teaser),
//! real paths answer it 200 and unknown paths answer it 404 (no soft-404). Staff who are
//! let by still see the full chrome on the same path.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::json;

const SOON: &str = "Nocturne returns soon";

fn publish(r: &Rig, slug: &str, text: &str) {
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, slug, slug).unwrap().id;
    let blocks = [json!({"kind": "heading", "level": 2, "text": text})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

async fn get(r: &Rig, url: &str, who: Option<&Who>) -> (u16, String) {
    let mut b = axum::http::Request::builder().uri(url);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let (code, _, body) = r.send(b.body(axum::body::Body::empty()).unwrap()).await;
    (code, body)
}

#[tokio::test]
async fn teaser_is_bare_and_unknown_paths_404() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let editor = r.editor(&owner);
    publish(&r, "coming-soon", SOON);
    publish(&r, "about", "The real about page");
    let full = get(&r, "/coming-soon", None).await.1;
    assert!(
        full.contains("href=\"/about\""),
        "curtain off: full nav {full}"
    );

    let on = Some(r#"{"on": true}"#);
    let url = "/p/curtain/admin/switch";
    assert_eq!(r.call("POST", url, Some(&owner), true, on).await.0, 200);

    for p in ["/", "/about", "/coming-soon", "/account"] {
        let (code, body) = get(&r, p, None).await;
        assert_eq!(code, 200, "{p}: a real path");
        assert!(body.contains(SOON), "{p}: {body}");
        for gone in ["<nav", "li-nav-open", "href=\"/about\"", "li-report-link"] {
            assert!(!body.contains(gone), "{p}: {gone} on the teaser");
        }
    }
    for p in [
        "/this-page-should-404-xyz",
        "/login",
        "/accounts",
        "/nope/x",
        "/%61bout",
    ] {
        let (code, body) = get(&r, p, None).await;
        assert_eq!(code, 404, "{p}: unknown path answers 404");
        assert!(body.contains(SOON), "{p}: still the teaser {body}");
    }
    let staff = get(&r, "/coming-soon", Some(&editor)).await.1;
    assert!(
        staff.contains("href=\"/about\""),
        "staff: full chrome {staff}"
    );
}
