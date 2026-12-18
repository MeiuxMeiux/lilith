//! DS-05: an owner enables embed providers in the content plugin's settings; a published
//! page with a provider share URL then shows the click-to-load facade (no third-party
//! URL in the HTML) and its CSP gains `frame-src` for exactly the enabled origins.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::json;

async fn page(r: &Rig) -> (u16, String, String) {
    let (code, res, html) = r.call("GET", "/mix", None, false, None).await;
    let csp = res.headers().get("content-security-policy").unwrap();
    (code, csp.to_str().unwrap().to_string(), html)
}

async fn set(r: &Rig, owner: &Who, on: &[&str]) {
    let body = json!({"settings": {"embed_providers": on}}).to_string();
    let url = "/admin/api/plugins/content/settings";
    let (code, _, t) = r.call("PUT", url, Some(owner), true, Some(&body)).await;
    assert_eq!(code, 200, "{t}");
}

#[tokio::test]
async fn enabled_provider_renders_a_facade_and_widens_frame_src() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, "mix", "Mix").unwrap().id;
    let sc = "https://soundcloud.com/nocturne/night-set-01";
    let blocks = [json!({"kind": "embed", "url": sc, "title": "Night set"})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();

    // Nothing enabled: a plain link, the strict CSP.
    let (code, csp, html) = page(&r).await;
    assert_eq!(code, 200, "{html}");
    assert!(
        !html.contains("data-provider") && !csp.contains("frame-src"),
        "{csp}"
    );

    set(&r, &owner, &["soundcloud"]).await;
    let (_, csp, html) = page(&r).await;
    assert!(
        html.contains("data-island=\"embed\" data-provider=\"soundcloud\""),
        "{html}"
    );
    assert!(!html.contains("soundcloud.com"), "third-party URL in page");
    assert!(
        csp.contains("frame-src 'self' https://w.soundcloud.com;"),
        "{csp}"
    );
    assert!(!csp.contains("youtube"), "{csp}");

    set(&r, &owner, &[]).await;
    let (_, csp, html) = page(&r).await;
    assert!(
        !html.contains("data-provider") && !csp.contains("frame-src"),
        "{csp}"
    );
    let bad = json!({"settings": {"embed_providers": ["evil"]}}).to_string();
    let put = "/admin/api/plugins/content/settings";
    let code = r.call("PUT", put, Some(&owner), true, Some(&bad)).await.0;
    assert_eq!(code, 400, "unknown provider refused");
}
