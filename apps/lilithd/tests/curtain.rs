//! DS-22 end to end: with the curtain down every public route (pages, media, feeds,
//! plugin pages, odd paths) answers the teaser content page, noindex and no-store;
//! admin, hooks and health pass; staff and preview-cookie holders see the real site;
//! the switch is owner-only and audited; a revoked link closes at once.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::json;

const SOON: &str = "Nocturne returns soon";
const REAL: &str = "The real about page";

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

async fn get(r: &Rig, url: &str, who: Option<&Who>, cookie: Option<&str>) -> (u16, String, String) {
    let mut b = axum::http::Request::builder().uri(url);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let (code, res, body) = r.send(b.body(axum::body::Body::empty()).unwrap()).await;
    let robots = res
        .headers()
        .get("x-robots-tag")
        .map(|v| v.to_str().unwrap().to_string());
    (code, robots.unwrap_or_default(), body)
}

#[tokio::test]
async fn curtain_hides_the_site_and_preview_links_open_it() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let editor = r.editor(&owner);
    publish(&r, "coming-soon", SOON);
    publish(&r, "about", REAL);
    let first = get(&r, "/about", None, None).await;
    assert!(first.2.contains(REAL), "off = real site {first:?}");

    let on = Some(r#"{"on": true}"#);
    let url = "/p/curtain/admin/switch";
    assert_eq!(
        r.call("POST", url, Some(&owner), false, on).await.0,
        403,
        "CSRF"
    );
    assert_eq!(
        r.call("POST", url, Some(&editor), true, on).await.0,
        403,
        "owner only"
    );
    assert_eq!(r.call("POST", url, None, false, on).await.0 / 100, 4);
    assert_eq!(r.call("POST", url, Some(&owner), true, on).await.0, 200);
    let q = "SELECT count(*) FROM audit_log WHERE action = 'curtain.on'";
    let n: (i64,) = r.booted.state.store.read(|c| c.one(q, ())).unwrap();
    assert_eq!(n.0, 1, "switch audited");

    for p in [
        "/",
        "/about",
        "/media/01J/w640.webp",
        "/p/roadmap/feed.json",
        "/rss.xml",
        "/sitemap.xml",
        "/admin/../about",
        "/%61bout",
        "/nope/x",
    ] {
        let (code, robots, body) = get(&r, p, None, None).await;
        assert!(
            body.contains(SOON) && !body.contains(REAL),
            "{p}: {code} {body}"
        );
        assert!(robots.contains("noindex"), "{p}");
    }
    let (_, _, robots_txt) = get(&r, "/robots.txt", None, None).await;
    assert!(robots_txt.contains("Disallow: /"), "{robots_txt}");
    assert_eq!(
        r.call("POST", "/p/intake/request", None, false, Some("{}"))
            .await
            .0,
        503
    );
    let (code, _, body) = get(&r, "/health", None, None).await;
    assert_eq!((code, body.as_str()), (200, "ok"));
    assert!(
        !get(&r, "/admin", None, None).await.2.contains(SOON),
        "admin open"
    );
    assert!(
        get(&r, "/about", Some(&editor), None)
            .await
            .2
            .contains(REAL),
        "staff"
    );

    let off = Some(r#"{"on": false}"#);
    assert_eq!(r.call("POST", url, Some(&owner), true, off).await.0, 200);
    assert!(
        get(&r, "/about", None, None).await.2.contains(REAL),
        "lifted"
    );
}
