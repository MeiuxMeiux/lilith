//! DS-25: a published `mix_list` renders our cards with `{provider, media}` only; the
//! CSP gains frame-src for the enabled player and, only when the list asks for the mini
//! bar, script-src for that provider's widget origin (on that page only).
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

async fn csp(r: &Rig, path: &str) -> (String, String) {
    let (code, res, html) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{html}");
    let csp = res.headers().get("content-security-policy").unwrap();
    (csp.to_str().unwrap().to_string(), html)
}

#[tokio::test]
async fn bar_on_adds_only_the_widget_script_origin() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let url = "/admin/api/plugins/content";
    let on = Some("{\"enabled\":true}");
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let body = json!({"settings": {"embed_providers": ["soundcloud"]}}).to_string();
    let put = "/admin/api/plugins/content/settings";
    assert_eq!(
        r.call("PUT", put, Some(&owner), true, Some(&body)).await.0,
        200
    );
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let revs = Revisions::new(store, clock);
    for (slug, bar) in [("mixes", true), ("sets", false)] {
        let id = tree.create(None, Kind::Page, slug, "Mixes").unwrap().id;
        let mix = json!({"title": "Night set", "url": "https://soundcloud.com/nocturne/night-set-01",
            "length": "58:12", "genres": ["House"], "cover": "/p/media/m1/768.jpg"});
        let b = [json!({"kind": "mix_list", "bar": bar, "mixes": [mix]})];
        revs.save(&id, &b, "owner").unwrap();
        tree.publish(&id).unwrap();
    }
    let (with_bar, html) = csp(&r, "/mixes").await;
    assert!(html.contains("data-island=\"mixes\" data-bar"), "{html}");
    assert!(!html.contains("soundcloud.com") && !html.contains("<script src=\"https"));
    assert!(
        with_bar.contains("script-src 'self' https://w.soundcloud.com;"),
        "{with_bar}"
    );
    assert!(
        with_bar.contains("frame-src 'self' https://w.soundcloud.com"),
        "{with_bar}"
    );
    let (no_bar, html) = csp(&r, "/sets").await;
    assert!(html.contains("data-island=\"mixes\"") && !html.contains("data-bar"));
    assert!(no_bar.contains("script-src 'self';"), "{no_bar}");
}
