//! W1-11: the public site at `/`. The Nocturne fixture converts to a portable folder,
//! imports through C6-09, and `GET /` renders it through the skin: page title, no inline
//! script, CSP header. Unknown pages get the skin 404; API prefixes stay bare 404s; a new
//! revision or unpublish shows on the next request (cache evicted).
#![cfg(feature = "content")]

use crate::rig;

use std::path::Path;
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

async fn get(r: &Rig, path: &str) -> (u16, String, String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let h = |k: &str| {
        res.headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    assert!(
        !h("content-security-policy").is_empty(),
        "{path}: CSP header"
    );
    (code, h("content-type").to_string(), text)
}

/// Every executable `<script>` has a `src`. The skin's JSON-LD block is data (browsers
/// never run `application/ld+json`), so it is the one inline tag allowed.
fn no_inline_script(html: &str) {
    for (i, _) in html.match_indices("<script") {
        let tag = &html[i..html[i..].find('>').map_or(html.len(), |j| i + j)];
        let data = tag.contains("type=\"application/ld+json\"");
        assert!(data || tag.contains(" src="), "inline script: {tag}");
    }
}

type Clock = lilith_plugin_content::Clock;

/// Enable content and import the converted Nocturne fixture (six published pages).
async fn nocturne(r: &Rig) -> (lilith_store::Store, Clock) {
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture, &folder).unwrap(), 6);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(store.clone(), clock.clone(), RenderCfg::default());
    let report = port.import(&folder).unwrap();
    assert_eq!(report.added.len(), 6, "{report:?}");
    (store, clock)
}

#[tokio::test]
async fn nocturne_fixture_serves_at_root_and_publish_shows_at_once() {
    let r = rig();
    assert_eq!(get(&r, "/").await.0, 404, "content off = no site");
    let (store, clock) = nocturne(&r).await;
    let (code, ct, html) = get(&r, "/").await;
    assert_eq!((code, ct.as_str()), (200, "text/html; charset=utf-8"));
    assert!(html.contains("<title>Nocturne</title>"), "{html}");
    assert!(html.contains("Focus after dark") && html.contains("Start free"));
    no_inline_script(&html);
    let (code, _, html) = get(&r, "/pricing/").await;
    assert_eq!(code, 200);
    assert!(html.contains("<title>Pricing</title>") && html.contains("Simple plans."));

    let (code, ct, html) = get(&r, "/no-such-page").await;
    assert_eq!((code, ct.as_str()), (404, "text/html; charset=utf-8"));
    assert!(html.contains("Not found"));
    for p in ["/admin/api/nope", "/p/nope", "/assets/nope.js", "/a/../etc"] {
        let (code, _, body) = get(&r, p).await;
        assert_eq!(code, 404, "{p}");
        assert!(!body.contains("<html"), "{p}: bare 404, no site page");
    }

    // a new revision shows on the next request; unpublish hides the page
    assert!(get(&r, "/about").await.2.contains("<title>About</title>"));
    let revs = Revisions::new(store.clone(), clock.clone());
    let blocks = [json!({"kind": "heading", "level": 2, "text": "Moonlit update"})];
    revs.save("fixture-about", &blocks, "owner").unwrap();
    assert!(get(&r, "/about").await.2.contains("Moonlit update"));
    Tree::new(store, clock).to_draft("fixture-about").unwrap();
    assert_eq!(get(&r, "/about").await.0, 404);
}

#[tokio::test]
async fn pages_carry_nav_chrome_and_a_hashed_token_stylesheet() {
    let r = rig();
    let (store, clock) = nocturne(&r).await;
    let (_, _, html) = get(&r, "/features").await;
    let header = &html[html.find("<header").unwrap()..html.find("</header>").unwrap()];
    let order: Vec<usize> = ["Features", "Pricing", "Changelog", "About", "Contact"]
        .iter()
        .map(|l| {
            header
                .find(&format!(">{l}</a>"))
                .unwrap_or_else(|| panic!("{l}: {header}"))
        })
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "copy.toml nav order");
    assert!(header.contains("<a href=\"/features\" aria-current=\"page\">Features</a>"));
    assert!(html.contains("<footer class=\"li-site-footer\"><p>Nocturne</p>"));

    // the template autoescapes `/` in attributes as `&#x2f;` (browsers decode it)
    let html = html.replace("&#x2f;", "/");
    let at = html.find("href=\"/assets/skin.").expect("stylesheet link") + 6;
    let href = &html[at..at + html[at..].find('"').unwrap()];
    assert!(
        lilith_kernel::http::is_hashed_name(&href["/assets/".len()..]),
        "{href}"
    );
    let (code, ct, css) = get(&r, href).await;
    assert_eq!((code, ct.as_str()), (200, "text/css; charset=utf-8"));
    assert!(css.contains("--li-bg:") && css.contains(".li-site-header"));
    assert_eq!(
        get(&r, "/assets/skin.css").await.0,
        404,
        "unhashed name stays 404"
    );

    // unpublishing a page drops it from every cached page's nav
    assert!(get(&r, "/pricing").await.2.contains(">About</a>"));
    Tree::new(store, clock).to_draft("fixture-about").unwrap();
    assert!(!get(&r, "/pricing").await.2.contains(">About</a>"));
    assert!(!get(&r, "/no-such-page").await.2.contains(">About</a>"));
}
