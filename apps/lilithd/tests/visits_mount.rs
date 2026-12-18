//! OH-02b: lilithd mounts the visits plugin behind feature `visits` (off by default), lists
//! its panel (`li-admin-visits`, `visits.view`) while enabled, and serves the panel's
//! api.js contract (ui/admin/visits/src/api.js) through the real host: an anonymous HTML
//! page view is counted by the app-wide hook; staff views are not.
#![cfg(all(feature = "visits", feature = "content"))]

use crate::rig;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::{parse, Rig, Who};
use serde_json::Value;

/// A Nocturne reader's browser asking for an HTML page.
async fn view(r: &Rig, path: &str, who: Option<&Who>) -> (u16, String) {
    let mut b = Request::get(path)
        .header("accept", "text/html")
        .header("accept-language", "pt-BR,pt;q=0.9")
        .header(
            "user-agent",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) Mobile",
        );
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let (code, res, _) = r.send(b.body(Body::empty()).unwrap()).await;
    let ctype = res
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string());
    (code, ctype.unwrap_or_default())
}

async fn get(r: &Rig, url: &str, who: &Who) -> (u16, Value) {
    let (code, _, text) = r.call("GET", url, Some(who), false, None).await;
    (code, parse(&text))
}

/// The summary once the worker has written `want` views (polls; the queue is async).
async fn total(r: &Rig, who: &Who, want: i64) -> Value {
    for _ in 0..100 {
        let (code, s) = get(r, "/p/visits/api/summary", who).await;
        assert_eq!(code, 200, "{s}");
        if s["total"].as_i64() == Some(want) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("total never reached {want}");
}

#[tokio::test]
async fn registers_off_then_lists_its_panel_and_gates_the_api() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "visits"), "not registered");
    assert!(
        !p.is_enabled("visits").unwrap(),
        "off until a product enables it"
    );
    let (code, _, _) = r.call("GET", "/p/visits/ping", None, false, None).await;
    assert_eq!(code, 404, "disabled = 404");
    p.enable("visits").unwrap();
    let (code, _, text) = r.call("GET", "/p/visits/ping", None, false, None).await;
    assert_eq!((code, text.as_str()), (200, "visits ok"));
    let owner = r.owner();
    let who = r.who(owner.user);
    let (code, nav) = get(&r, "/admin/api/nav", &who).await;
    assert_eq!(code, 200);
    let panel = nav["panels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["plugin"] == "visits");
    let panel = panel.expect("visits panel in the owner nav");
    assert_eq!(
        (panel["tag"].as_str(), panel["perm"].as_str()),
        (Some("li-admin-visits"), Some("visits.view"))
    );
    let (code, _, _) = r
        .call("GET", "/p/visits/api/summary", None, false, None)
        .await;
    assert_eq!(code, 401, "no session");
    let editor = r.editor(&owner);
    let (code, v) = get(&r, "/p/visits/api/summary", &editor).await;
    assert_eq!((code, v["error"].as_str()), (403, Some("forbidden")));
    let forget = "/p/visits/api/forget?before=2026-01-01";
    let (code, _, text) = r.call("POST", forget, Some(&owner), true, None).await;
    assert_eq!(
        (code, parse(&text)["error"].as_str()),
        (403, Some("step_up"))
    );
}

/// Content on and the converted Nocturne fixture imported (six published pages).
fn nocturne(r: &Rig) {
    r.booted.state.plugins.enable("content").unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture, &folder).unwrap(), 6);
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(r.booted.state.store.clone(), clock, RenderCfg::default());
    assert_eq!(port.import(&folder).unwrap().added.len(), 6);
}

#[tokio::test]
async fn seeded_nocturne_views_count_in_the_panel_contract_shape() {
    let r = rig::rig();
    nocturne(&r);
    r.booted.state.plugins.enable("visits").unwrap();
    let owner = r.owner();
    let (code, ctype) = view(&r, "/", None).await;
    assert_eq!((code, ctype.as_str()), (200, "text/html; charset=utf-8"));
    assert_eq!(view(&r, "/no-such-page", None).await.0, 404);
    view(&r, "/", Some(&owner)).await; // staff: never counted
    view(&r, "/p/visits/ping", None).await; // plugin path: never counted
    let s = total(&r, &owner, 2).await;
    let day = &s["days"][0];
    assert!(day["day"].as_str().is_some_and(|d| d.len() == 10), "{s}");
    let got = (
        day["n"].as_i64(),
        s["uniques"].as_i64(),
        s["anonymous"].as_i64(),
    );
    assert_eq!(got, (Some(2), Some(1), Some(0)), "{s}");
    let (_, pages) = get(&r, "/p/visits/api/pages", &owner).await;
    let want = serde_json::json!([{"path": "(404)", "n": 1}, {"path": "/", "n": 1}]);
    assert_eq!(pages["rows"], want);
    let (_, refs) = get(&r, "/p/visits/api/referrers", &owner).await;
    assert_eq!(refs["rows"], serde_json::json!([{"host": "", "n": 2}]));
    let (_, dev) = get(&r, "/p/visits/api/devices", &owner).await;
    assert_eq!(
        dev["rows"],
        serde_json::json!([{"device": "mobile", "n": 2}])
    );
}
