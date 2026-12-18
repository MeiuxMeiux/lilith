//! W7-04e: lilithd serves `POST /mcp` on the app (Bearer agent token only): tools/list
//! shows the content tools once content is enabled, an agent publish reaches the site's
//! IndexNow queue after commit (one recorded ping), a dry run does not, no token is 401.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::agent::{self, Agents, Scope};
use lilith_auth::webauthn::SystemClock;
use lilith_egress::replay::save;
use lilith_egress::Response;
use lilith_plugin_content::Kind;
use lilith_store::Conn;
use lilithd::site::indexnow::{Ping, ENDPOINT};
use lilithd::wire::content;
use serde_json::{json, Value};

struct Quiet;

impl agent::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &agent::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Booted with a domain, content enabled, `site.indexnow` on and a recorded 202 ping.
fn booted() -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!("{}domain = \"nocturne.example\"\n", rig::TOML);
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), rig::SHELL_JS).unwrap();
    let r = rig::reboot(dir);
    r.booted.state.plugins.enable("content").unwrap();
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             VALUES ('site', 1, '{\"indexnow\":true}', 0, 'nocturne-test')";
    let store = &r.booted.state.store;
    store.write(|c| c.execute(q, []).map(|_| ())).unwrap();
    let fx = r.dir.path().join("fixtures");
    std::fs::create_dir_all(&fx).unwrap();
    #[rustfmt::skip]
    let res = Response { status: 202, url: ENDPOINT.into(), headers: Vec::new(), body: Vec::new() };
    save(&fx, "POST", &res).unwrap();
    r
}

/// The owner (stepped up) mints an agent token with `scopes`.
fn mint(r: &rig::Rig, scopes: &[Scope]) -> String {
    let st = &r.booted.state;
    let up = r.step_up(&r.owner());
    let session = st.sessions.resolve(&st.store, &up.issued.token).unwrap();
    let agents = Agents::new(Arc::new(SystemClock));
    let day = 24 * 60 * 60 * 1000;
    let m = agents.mint(&st.store, &Quiet, &session, "Nocturne bot", scopes, day);
    m.unwrap().token
}

async fn rpc(r: &rig::Rig, token: Option<&str>, method: &str, params: Value) -> (u16, Value) {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let mut b = Request::builder().method("POST").uri("/mcp");
    b = b.header("content-type", "application/json");
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let (code, _, text) = r.send(b.body(Body::from(body.to_string())).unwrap()).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[tokio::test]
async fn no_token_is_401() {
    let r = booted();
    let (code, _) = rpc(&r, None, "tools/list", json!({})).await;
    assert_eq!(code, 401);
}

#[tokio::test]
async fn agent_publish_reaches_indexnow_after_commit() {
    let r = booted();
    let tok = mint(&r, &[Scope::ContentView, Scope::ContentPublish]);
    let (code, list) = rpc(&r, Some(&tok), "tools/list", json!({})).await;
    assert_eq!(code, 200, "{list}");
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for n in ["pages.list", "pages.get", "pages.set_status"] {
        assert!(names.contains(&n), "{n} in {names:?}");
    }
    let tree = content::tree(&r.booted.state.store, &r.booted.index);
    let id = tree.create(None, Kind::Page, "about", "About").unwrap().id;
    let call = |dry: bool| {
        json!({"name": "pages.set_status",
        "arguments": {"id": id, "to": "published", "dry_run": dry}})
    };
    let (_, d) = rpc(&r, Some(&tok), "tools/call", call(true)).await;
    assert_eq!(d["result"]["structuredContent"]["dry_run"], true, "{d}");
    let q = &r.booted.index;
    assert_eq!(q.flush().await, None, "a dry run queues nothing");
    let (_, p) = rpc(&r, Some(&tok), "tools/call", call(false)).await;
    let got = &p["result"]["structuredContent"]["result"];
    assert_eq!(got["status"], "published", "{p}");
    assert_eq!(q.flush().await, Some(Ok(Ping::Sent(202))));
    assert_eq!(q.pings(), 1, "the agent publish pinged once");
}

/// SEC-ML M11: requests reuse one registry until the plugin state moves.
#[tokio::test]
async fn registry_is_cached_per_plugin_generation() {
    let r = booted();
    let tok = mint(&r, &[Scope::ContentView]);
    let count = |list: &Value| list["result"]["tools"].as_array().map_or(0, Vec::len);
    let (_, a) = rpc(&r, Some(&tok), "tools/list", json!({})).await;
    let (_, b) = rpc(&r, Some(&tok), "tools/list", json!({})).await;
    assert_eq!((r.booted.mcp.builds(), count(&a)), (1, count(&b)), "{a}");
    r.booted.state.plugins.disable("content").unwrap();
    let (_, c) = rpc(&r, Some(&tok), "tools/list", json!({})).await;
    assert_eq!(r.booted.mcp.builds(), 2, "a disable rebuilds");
    assert!(count(&c) < count(&a), "content tools gone: {c}");
}
