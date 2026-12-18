//! Q13-04b: headless page weight of the Nocturne home. Boots a temp app, imports the
//! Nocturne fixture (publishes its pages), GETs `/` plus every same-origin asset it loads up
//! front: stylesheets, scripts (islands loader), each `data-island` entry and its static
//! imports (never `import()` lazy chunks). `LILITH_BUDGET_OUT=<file>` gets the page bytes for
//! `scripts/budgets.sh` (docs/BUDGETS.md page-home rows); else 200s + a sanity cap only.
#![cfg(feature = "content")]

use crate::rig;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Clock, Portable, RenderCfg};
use rig::{rig, Rig};
use tower::ServiceExt;

/// Far above today's page; the docs/BUDGETS.md page-home rows are the real gate.
const SANITY: usize = 512 * 1024;

/// `GET path` signed out: (status, body bytes).
async fn get(r: &Rig, path: &str) -> (u16, Vec<u8>) {
    let req = Request::builder().uri(path).body(Body::empty()).unwrap();
    let res = r.app.clone().oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (code, body.to_vec())
}

/// The text after `key` up to the next `end` char.
fn after<'a>(s: &'a str, key: &str, end: char) -> Option<&'a str> {
    let at = s.find(key)? + key.len();
    Some(&s[at..at + s[at..].find(end)?])
}

/// Same-origin stylesheets (`<link rel=stylesheet|modulepreload|preload>`) and `<script src>`.
fn page_assets(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in html.match_indices('<') {
        let tag = after(&html[at..], "<", '>').unwrap_or("");
        let url = match tag.split(' ').next() {
            Some("link") => match after(tag, " rel=\"", '"') {
                Some("stylesheet" | "modulepreload" | "preload") => after(tag, " href=\"", '"'),
                _ => None,
            },
            Some("script") => after(tag, " src=\"", '"'),
            _ => None,
        };
        out.extend(url.map(str::to_string));
    }
    out.retain(|u| u.starts_with('/') && !u.starts_with("//"));
    out
}

/// Static import specifiers (`import ... from 'x'`, minified `import{a}from'x'` (DS-99), `import 'x'`, `export ... from 'x'`);
/// dynamic `import()` is a lazy chunk and never counted.
fn static_imports(js: &str) -> Vec<String> {
    let lines = js.lines().map(str::trim);
    let kw = |l: &str, k: &str| {
        l.strip_prefix(k)
            .is_some_and(|r| r.starts_with([' ', '{', '*', '\'', '"']))
    };
    let fixed = lines.filter(|l| kw(l, "import") || (kw(l, "export") && l.contains("from")));
    let spec = |l: &str| {
        let q = l.rfind(['\'', '"'])?;
        let p = l[..q].rfind(['\'', '"'])?;
        Some(l[p + 1..q].to_string())
    };
    fixed.filter_map(spec).collect()
}

/// Resolve `spec` (relative or absolute path) against the module URL `base`.
fn resolve(base: &str, spec: &str) -> String {
    if spec.starts_with('/') {
        return spec.to_string();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for seg in spec.split('/') {
        match seg {
            "." => {}
            ".." => drop(parts.pop()),
            s => parts.push(s),
        }
    }
    parts.join("/")
}

#[tokio::test]
async fn nocturne_home_weight() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    convert(&fixture, &folder).unwrap();
    let clock: Clock = Arc::new(|| 1_795_060_380_000);
    let store = r.booted.state.store.clone();
    let port = Portable::new(store, clock, RenderCfg::default());
    port.import(&folder).unwrap();

    let (code, mut page) = get(&r, "/").await;
    let html = String::from_utf8(page.clone()).unwrap();
    assert_eq!(code, 200, "{html}");
    let mut queue = page_assets(&html);
    let loader = queue.iter().find(|u| u.contains("/assets/islands."));
    let v = match loader {
        Some(l) => after(
            &String::from_utf8(get(&r, l).await.1).unwrap(),
            "const V='",
            '\'',
        )
        .expect("the loader declares V")
        .to_string(),
        None => String::new(),
    };
    for (at, _) in html.match_indices(" data-island=\"") {
        let name = after(&html[at..], "=\"", '"').unwrap();
        assert!(!v.is_empty(), "island {name} without the loader");
        queue.push(format!("/assets/islands/{v}/site-islands/{name}.js"));
    }
    let (mut seen, mut fetched) = (BTreeSet::new(), Vec::new());
    while let Some(u) = queue.pop() {
        if !seen.insert(u.clone()) {
            continue;
        }
        let (code, bytes) = get(&r, &u).await;
        assert_eq!(code, 200, "{u}");
        if u.ends_with(".js") {
            let js = String::from_utf8_lossy(&bytes);
            queue.extend(static_imports(&js).iter().map(|s| resolve(&u, s)));
        }
        fetched.push(format!("{u} {}", bytes.len()));
        page.extend_from_slice(&bytes);
    }
    let n = page.len();
    eprintln!("page-home {n} B raw: / + {}", fetched.join(", "));
    assert!(!fetched.is_empty(), "home loads no stylesheet: {html}");
    assert!(n < SANITY, "page-home {n} B >= sanity {SANITY}");
    if let Some(out) = std::env::var_os("LILITH_BUDGET_OUT") {
        let out = Path::new(&out);
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(out, &page).unwrap();
    }
}
