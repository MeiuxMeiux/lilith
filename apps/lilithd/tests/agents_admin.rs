//! Agent tokens for the owner (`/admin/api/agents`): anon 401, no CSRF 403, stale
//! step-up 401, an editor 403, forbidden/unknown scopes 400. The owner mints a
//! content.view + content.edit token, shown once (no-store); it drives `POST /mcp`:
//! `pages.save_blocks` on a draft works, `pages.set_status` is refused and the page
//! stays a draft. The list and the audit chain never hold the token; revoke -> 401.
#![cfg(feature = "content")]

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use lilith_plugin_content::{Kind, Status};
use lilithd::wire::content;
use rig::parse;
use serde_json::{json, Value};

const AGENTS: &str = "/admin/api/agents";

fn body(scopes: &[&str]) -> String {
    json!({"label": "Nocturne laptop", "scopes": scopes, "days": 90}).to_string()
}

async fn rpc(r: &rig::Rig, tok: &str, method: &str, params: Value) -> (u16, Value) {
    let b = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {tok}"))
        .body(Body::from(b.to_string()))
        .unwrap();
    let (code, _, text) = r.send(req).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[tokio::test]
async fn owner_mints_a_draft_token_that_drives_mcp_then_revokes_it() {
    let r = rig::rig();
    r.booted.state.plugins.enable("content").unwrap();
    let owner = r.owner();
    let ok = body(&["content.view", "content.edit"]);

    assert_eq!(
        r.call("GET", AGENTS, None, false, None).await.0,
        401,
        "anon list"
    );
    assert_eq!(
        r.call("POST", AGENTS, None, false, Some(&ok)).await.0,
        401,
        "anon mint"
    );
    let fresh = r.step_up(&owner);
    let (code, _, _) = r.call("POST", AGENTS, Some(&fresh), false, Some(&ok)).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, _, text) = r.call("POST", AGENTS, Some(&owner), true, Some(&ok)).await;
    assert_eq!(code, 401, "stale step-up: {text}");
    let ed = r.step_up(&r.editor(&owner));
    let (code, _, _) = r.call("POST", AGENTS, Some(&ed), true, Some(&ok)).await;
    assert_eq!(code, 403, "an editor lacks agents.manage");
    for bad in [body(&["secrets.read"]), body(&["nope.do"]), body(&[])] {
        let (code, _, text) = r.call("POST", AGENTS, Some(&fresh), true, Some(&bad)).await;
        assert_eq!(code, 400, "{bad}: {text}");
    }

    let (code, res, text) = r.call("POST", AGENTS, Some(&fresh), true, Some(&ok)).await;
    assert_eq!(code, 201, "{text}");
    let cache = res
        .headers()
        .get("cache-control")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(cache.contains("no-store"), "{cache}");
    let v = parse(&text);
    let (id, tok) = (v["id"].as_str().unwrap(), v["token"].as_str().unwrap());

    let tree = content::tree(&r.booted.state.store, &r.booted.index);
    let page = tree.create(None, Kind::Page, "notes", "Notes").unwrap().id;
    let call = |name: &str, args: Value| json!({"name": name, "arguments": args});
    let save = json!({"id": page, "base_rev": 0,
        "blocks": [{"kind": "heading", "level": 2, "text": "Dusk"}]});
    let (code, s) = rpc(&r, tok, "tools/call", call("pages.save_blocks", save)).await;
    assert_eq!(code, 200, "{s}");
    assert_eq!(s["result"]["structuredContent"]["result"]["rev"], 1, "{s}");
    let publish = json!({"id": page, "to": "published"});
    let (_, p) = rpc(&r, tok, "tools/call", call("pages.set_status", publish)).await;
    assert_ne!(
        p["result"]["structuredContent"]["result"]["status"], "published",
        "{p}"
    );
    assert_eq!(tree.get(&page).unwrap().status, Status::Draft, "{p}");

    let (code, _, list) = r.call("GET", AGENTS, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{list}");
    assert!(
        list.contains("Nocturne laptop") && !list.contains(tok),
        "{list}"
    );
    let q = "SELECT COUNT(*) FROM audit_log WHERE instr(data, ?1) > 0";
    let st = &r.booted.state.store;
    assert_eq!(
        st.read(|c| c.one::<(i64,)>(q, [tok])).unwrap().0,
        0,
        "no token in audit"
    );

    let gone = format!("{AGENTS}/{id}");
    assert_eq!(
        r.call("DELETE", &gone, Some(&owner), true, None).await.0,
        401,
        "stale"
    );
    assert_eq!(
        r.call("DELETE", &gone, Some(&fresh), true, None).await.0,
        204
    );
    assert_eq!(
        rpc(&r, tok, "tools/list", json!({})).await.0,
        401,
        "revoked"
    );
}
