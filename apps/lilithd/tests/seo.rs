//! W4-05 (Pheme): root SEO files over the Nocturne fixture plus one journal post.
//! sitemap/rss/llms list only published nodes (drafts never); robots points at the
//! sitemap; all signed out. security.txt + JSON-LD parsing: seo_security.rs.
#![cfg(feature = "content")]

use crate::rig;

use std::path::Path;
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Clock, Kind, Portable, RenderCfg, Tree};
use rig::{rig, Rig};

const BASE: &str = "http://localhost";

async fn get(r: &Rig, path: &str) -> (u16, String, String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok());
    (code, ct.unwrap_or("").to_string(), text)
}

/// Content on, the Nocturne pages imported, a published post and a draft post.
async fn nocturne(r: &Rig) {
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    convert(&fixture, &folder).unwrap();
    let store = r.booted.state.store.clone();
    let clock: Clock = Arc::new(|| 1_795_060_380_000);
    Portable::new(store.clone(), clock.clone(), RenderCfg::default())
        .import(&folder)
        .unwrap();
    let tree = Tree::new(store, clock);
    let area = tree.create(None, Kind::Area, "journal", "Journal").unwrap();
    let post = tree.create(Some(&area.id), Kind::Post, "first-light", "First <light>");
    tree.publish(&area.id).unwrap();
    tree.publish(&post.unwrap().id).unwrap();
    tree.create(Some(&area.id), Kind::Post, "secret-draft", "Draft")
        .unwrap();
}

#[tokio::test]
async fn root_files_list_published_content_only() {
    let r = rig();
    nocturne(&r).await;
    let (code, ct, xml) = get(&r, "/sitemap.xml").await;
    assert_eq!((code, ct.as_str()), (200, "application/xml; charset=utf-8"));
    for loc in [
        "/</loc>",
        "/pricing</loc>",
        "/journal</loc>",
        "/journal/first-light</loc>",
    ] {
        assert!(xml.contains(&format!("<loc>{BASE}{loc}")), "{loc}: {xml}");
    }
    assert!(
        xml.contains("<lastmod>2026-11-19T03:53:00Z</lastmod>"),
        "{xml}"
    );
    assert!(
        !xml.contains("secret-draft") && !xml.contains("/home<"),
        "{xml}"
    );

    let (code, ct, rss) = get(&r, "/rss.xml").await;
    assert_eq!(
        (code, ct.as_str()),
        (200, "application/rss+xml; charset=utf-8")
    );
    assert!(rss.contains("<title>First &lt;light&gt;</title>"), "{rss}");
    assert!(rss.contains(&format!("<link>{BASE}/journal/first-light</link>")));
    assert!(rss.contains("<pubDate>Thu, 19 Nov 2026 03:53:00 +0000</pubDate>"));
    assert_eq!(
        rss.matches("<item>").count(),
        1,
        "only the published post: {rss}"
    );

    let (code, _, llms) = get(&r, "/llms.txt").await;
    assert_eq!(code, 200);
    assert!(llms.starts_with("# Nocturne\n\n> "), "{llms}");
    assert!(
        llms.contains(&format!("- [Pricing]({BASE}/pricing)")),
        "{llms}"
    );
    assert!(llms.contains("- [First <light>](") && !llms.contains("secret-draft"));

    let (_, _, humans) = get(&r, "/humans.txt").await;
    assert!(
        humans.contains("Name: Nocturne\nLast update: 2026-11-19\n"),
        "{humans}"
    );
    let (code, ct, robots) = get(&r, "/robots.txt").await;
    assert_eq!((code, ct.as_str()), (200, "text/plain; charset=utf-8"));
    assert!(robots.contains("Disallow: /admin\n"), "{robots}");
    assert!(
        robots.ends_with(&format!("Sitemap: {BASE}/sitemap.xml\n")),
        "{robots}"
    );
}

#[tokio::test]
async fn content_off_lists_nothing_but_files_still_answer() {
    let r = rig();
    let (code, _, xml) = get(&r, "/sitemap.xml").await;
    assert_eq!(code, 200);
    assert!(!xml.contains("<url>"), "{xml}");
    assert_eq!(get(&r, "/rss.xml").await.2.matches("<item>").count(), 0);
    assert_eq!(get(&r, "/robots.txt").await.0, 200);
}
