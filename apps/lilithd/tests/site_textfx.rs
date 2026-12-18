//! W4-08c: a published text_fx page carries `data-island="textfx"` and the hashed islands
//! loader; the loader URL the page links to is 200 and immutable; the island module graph
//! is same-origin, immutable, versioned, small; the page CSP is unchanged.
#![cfg(feature = "content")]

use crate::rig;

use std::collections::HashMap;
use std::sync::Arc;

use lilith_plugin_content::blocks::{embed_providers, mix_list};
use lilith_plugin_content::{Kind, Revisions, Tree};
use lilithd::site::islands;
use rig::{rig, Rig};
use serde_json::json;

const JS: &str = "text/javascript; charset=utf-8";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";

/// No origin but a player's (provider frames, widget scripts) or hero-rope's SVG namespace.
fn no_origin(body: &str) -> bool {
    let all: Vec<&str> = embed_providers::PROVIDERS
        .iter()
        .map(|p| p.frame)
        .chain(mix_list::WIDGETS.iter().map(|w| w.1))
        .collect();
    let body = body.replace("http://www.w3.org/2000/svg", "");
    let rest = all.iter().fold(body.replace('\'', "/"), |b, o| {
        b.replace(&format!("{o}/"), "")
    });
    !rest.contains("http://") && !rest.contains("https://")
}

async fn get(r: &Rig, path: &str) -> (u16, [String; 3], String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let h = |k: &str| {
        let v = res.headers().get(k).and_then(|v| v.to_str().ok());
        v.unwrap_or("").to_string()
    };
    let hs = [
        h("content-type"),
        h("cache-control"),
        h("content-security-policy"),
    ];
    (code, hs, text)
}

async fn publish_textfx(r: &Rig) {
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, "fx", "Nocturne").unwrap().id;
    let blocks = [json!({"kind": "text_fx", "text": "Nocturne", "effect": "type+dust", "seed": 7})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

#[tokio::test]
async fn textfx_page_links_a_live_hashed_loader_and_versioned_island() {
    let r = rig();
    publish_textfx(&r).await;
    let (code, [_, _, csp], html) = get(&r, "/fx").await;
    assert_eq!(code, 200, "{html}");
    assert!(
        html.contains(
            "<li-textfx data-island=\"textfx\" effect=\"type+dust\" seed=\"7\"><h2>Nocturne</h2>"
        ),
        "{html}"
    );
    let html = html.replace("&#x2f;", "/");
    let at = html
        .find("<script type=\"module\" src=\"")
        .expect("islands script tag")
        + 27;
    let src = &html[at..at + html[at..].find('"').unwrap()];
    assert_eq!(src, islands::loader().0);
    assert!(
        lilith_kernel::http::is_hashed_name(&src["/assets/".len()..]),
        "{src}"
    );

    // the page CSP is the strict site policy: no unsafe-inline scripts, no other origin
    assert!(
        csp.contains("script-src 'self'") && !csp.contains("unsafe-inline"),
        "{csp}"
    );
    assert!(!csp.contains("http"), "{csp}");

    let (code, [ct, cc, _], loader) = get(&r, src).await;
    assert_eq!((code, ct.as_str(), cc.as_str()), (200, JS, IMMUTABLE));
    let v = islands::version();
    assert!(loader.contains(&format!("const V='{v}'")) && !loader.contains("__V__"));

    let (code, [ct, cc, _], shim) = get(&r, "/assets/islands/textfx.js").await;
    assert_eq!((code, ct.as_str(), cc.as_str()), (200, JS, IMMUTABLE));
    assert!(shim.contains(&format!("./{v}/site-islands/textfx.js")));
}

#[tokio::test]
async fn module_graph_is_same_origin_relative_and_small() {
    let r = rig();
    let v = islands::version();
    let srcs: HashMap<&str, &str> = islands::MODULES.iter().copied().collect();
    for (path, src) in islands::MODULES {
        let (code, [ct, cc, _], body) = get(&r, &format!("/assets/islands/{v}/{path}")).await;
        assert_eq!(
            (code, ct.as_str(), cc.as_str()),
            (200, JS, IMMUTABLE),
            "{path}"
        );
        assert_eq!(body, islands::minify_js(src), "{path} served minified");
        for line in src.lines().filter(|l| l.starts_with("import ")) {
            assert!(
                line.contains(" './") || line.contains(" '../"),
                "{path}: {line}"
            );
            let rel = line.rsplit(['\'']).nth(1).unwrap();
            let base = std::path::Path::new(path).parent().unwrap().join(rel);
            let norm = base.components().fold(Vec::new(), |mut a, c| {
                match c {
                    std::path::Component::ParentDir => drop(a.pop()),
                    c => a.push(c.as_os_str().to_string_lossy().to_string()),
                }
                a
            });
            let target = norm.join("/");
            assert!(
                srcs.contains_key(target.as_str()),
                "{path}: {target} not served"
            );
        }
        assert!(no_origin(&body), "{path}: origin");
    }
    for bad in [
        "/assets/islands/0000000000000000/kit/motion/gate.js",
        "/assets/islands/nope.js",
    ] {
        let (code, _, body) = get(&r, bad).await;
        assert_eq!(code, 404, "{bad}");
        assert!(!body.contains("<html"), "{bad}: bare 404");
    }
    let (code, _, _) = get(&r, &format!("/assets/islands/{v}/../Cargo.toml")).await;
    assert_eq!(code, 404);
}
