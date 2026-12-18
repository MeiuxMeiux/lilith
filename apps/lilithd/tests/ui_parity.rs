//! W1-07 route parity: every admin UI client call hits a real lilithd route.
//!
//! The scanner (`ui_parity_scan.rs`) lists `(METHOD, path)` pairs from
//! `ui/admin/*/src/*.js`; each is sent signed out through tower oneshot. An answer that
//! matches the router's 404 fallback (status and body of a surely-unknown path) is
//! missing, and so is a 405: the path exists but not for that METHOD, so the call the
//! UI makes still has no handler. Anything else (401/403 included) means the route
//! exists. Compiled plugins are enabled first (a disabled plugin's routes are 404 by
//! design, which would hide whether the UI's calls match them). Known gaps
//! live in `ui_parity.allow` (`METHOD path CARD`), which may only shrink: a listed
//! route that now exists, or is no longer called, fails the test.

#[path = "ui_parity_features.rs"]
mod features;
use crate::rig;
#[path = "ui_parity_scan.rs"]
mod scan;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::Request;

/// Every `ui/admin/*/src/*.js` minus packages whose feature is off (`ui_parity_features.rs`).
fn js_files() -> Vec<PathBuf> {
    let admin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/admin");
    let mut out = Vec::new();
    for panel in std::fs::read_dir(admin).unwrap().flatten() {
        let pkg = panel.file_name().to_string_lossy().into_owned();
        if let Some(f) = features::skipped_feature(&pkg) {
            println!("ui_parity: skipped ui/admin/{pkg} (needs --features {f})");
            continue;
        }
        let Ok(rd) = std::fs::read_dir(panel.path().join("src")) else {
            continue;
        };
        let js = rd.flatten().map(|e| e.path());
        out.extend(js.filter(|p| p.extension().is_some_and(|x| x == "js")));
    }
    out.sort();
    out
}

/// `(METHOD, path) -> card`; blank and `#` lines skipped, every entry needs a card id.
fn allow() -> BTreeMap<(String, String), String> {
    let text = include_str!("ui_parity.allow");
    let mut out = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(f.len(), 3, "allow line needs `METHOD path CARD`: {line}");
        let key = (f[0].to_string(), f[1].to_string());
        assert!(
            out.insert(key, f[2].to_string()).is_none(),
            "duplicate: {line}"
        );
    }
    out
}

async fn answer(r: &rig::Rig, method: &str, path: &str) -> (u16, String) {
    let req = Request::builder().method(method).uri(path);
    let (code, _, body) = r.send(req.body(Body::empty()).unwrap()).await;
    (code, body)
}

/// No handler for this METHOD + path: the 404 fallback, or a 405 (path known, method not).
fn is_missing(fallback: &(u16, String), got: &(u16, String)) -> bool {
    got == fallback || got.0 == 405
}

#[tokio::test]
async fn wrong_method_counts_as_missing() {
    let r = rig::rig();
    let fallback = answer(&r, "GET", "/admin/api/__ui_parity_no_such_route__").await;
    let get = answer(&r, "GET", "/health").await;
    let post = answer(&r, "POST", "/health").await;
    assert_eq!((get.0, post.0), (200, 405), "/health is GET-only");
    assert!(!is_missing(&fallback, &get));
    assert!(
        is_missing(&fallback, &post),
        "a 405 is not a route for the UI's call"
    );
}

#[test]
fn scanner_resolves_defs_templates_and_wrappers() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("api.js");
    let js = "export const BASE = '/p/nocturne';\n\
              export const URLS = {\n  one: `${BASE}/a`,\n  item: (id) => `${BASE}/a/${id}`,\n};\n\
              const wrap = (b, id) => `${b}/${id}`;\n\
              const x = await api.get(`${BASE}/list${q ? `?q=${q}` : ''}`);\n\
              api.put(URLS.item(7), {});\n\
              getJson(api, wrap(URLS.one, id), { method: 'DELETE' });\n";
    std::fs::write(&f, js).unwrap();
    let got: Vec<String> = scan::scan(&[f])
        .into_iter()
        .map(|(m, p)| format!("{m} {p}"))
        .collect();
    let s = scan::SAMPLE;
    let want = [
        format!("DELETE /p/nocturne/a/{s}"),
        "GET /p/nocturne/list".into(),
        format!("PUT /p/nocturne/a/{s}"),
    ];
    assert_eq!(got, want);
}

#[tokio::test]
async fn ui_parity_every_client_call_hits_a_route() {
    let calls = features::fixed(scan::scan(&js_files()));
    assert!(calls.len() > 20, "scanner found too little: {calls:?}");
    let r = rig::rig();
    r.enable_all();
    let fallback = answer(&r, "GET", "/admin/api/__ui_parity_no_such_route__").await;
    assert_eq!(fallback.0, 404, "fallback must be a 404");
    let allow = allow();
    let mut missing = BTreeSet::new();
    for (m, p) in &calls {
        if is_missing(&fallback, &answer(&r, m, p).await) {
            missing.insert((m.clone(), p.clone()));
        }
    }
    for (m, p) in calls.iter().filter(|k| !missing.contains(*k)) {
        println!("  routed: {m} {p}");
    }
    println!(
        "ui_parity: {} calls, {} missing:",
        calls.len(),
        missing.len()
    );
    for k in &missing {
        let card = allow.get(k).map_or("UNLISTED", String::as_str);
        println!("  {} {} {card}", k.0, k.1);
    }
    let unlisted: Vec<_> = missing.iter().filter(|k| !allow.contains_key(*k)).collect();
    let stale: Vec<_> = allow.keys().filter(|k| !missing.contains(*k)).collect();
    assert!(
        unlisted.is_empty(),
        "missing routes not in ui_parity.allow: {unlisted:?}"
    );
    assert!(
        stale.is_empty(),
        "now routed or no longer called; delete from ui_parity.allow: {stale:?}"
    );
}
