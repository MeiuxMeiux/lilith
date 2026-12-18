//! W7-03: the Dantalion agent feed. `POST /p/dantalion/ingest` takes only a bearer
//! agent token with scope `dantalion.ingest` (none or another scope: 401) and stages;
//! the MCP tools `dantalion.ingest` / `dantalion.staged` do the same on `POST /mcp`;
//! nothing reaches the archive until a person promotes (CSRF + `dantalion.label`).
#![cfg(feature = "dantalion")]

use crate::rig;

#[path = "rig/feed.rs"]
mod feed;

use feed::{archived, items, mint, post};
use lilith_auth::agent::Scope;
use rig::{parse, rig};
use serde_json::{json, Value};

#[tokio::test]
async fn bearer_ingest_and_mcp_tools_stage_only_until_a_person_promotes() {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("dantalion").unwrap();
    let url = "/p/dantalion/ingest";
    assert_eq!(post(&r, url, None, &items(&["a1"])).await.0, 401);
    let t = mint(
        &r,
        &owner,
        &[
            &[Scope::ContentView],
            &[Scope::DantalionIngest],
            &[Scope::DantalionIngest],
        ],
    );
    let (view, tok) = (&t[0], &t[1]);
    assert_eq!(
        post(&r, url, Some(view), &items(&["a1"])).await.0,
        401,
        "wrong scope"
    );
    let (code, v) = post(&r, url, Some(tok), &items(&["a1", "a2"])).await;
    assert_eq!(code, 202, "{v}");
    assert_eq!(v["staged"].as_array().unwrap().len(), 2);
    let bad = json!({"items": [{"id": "x", "kind": "post", "community": "nocturne", "created": 1, "extra": 1}]});
    let (_, v) = post(&r, url, Some(tok), &bad).await;
    assert_eq!(
        v["refused"].as_array().unwrap().len(),
        1,
        "closed key set: {v}"
    );

    let call = |name: &str, args: Value| {
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": name, "arguments": args}})
    };
    let (code, v) = post(
        &r,
        "/mcp",
        Some(tok),
        &call("dantalion.ingest", items(&["a3"])),
    )
    .await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        v["result"]["structuredContent"]["result"]["staged"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "{v}"
    );
    let (_, v) = post(&r, "/mcp", Some(tok), &call("dantalion.staged", json!({}))).await;
    let rows = v["result"]["structuredContent"]["result"]["rows"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows.len(), 3, "{v}");
    assert!(rows
        .iter()
        .all(|x| x["staged_by"].as_str().unwrap().starts_with("agent:")));
    assert_eq!(archived(&r), 0, "nothing reaches the archive unpromoted");
    // Review G4: a second ingest token sees only its own staged rows.
    let other = t[2].clone();
    assert_eq!(post(&r, url, Some(&other), &items(&["b1"])).await.0, 202);
    let mine = |v: &Value| {
        v["result"]["structuredContent"]["result"]["rows"]
            .as_array()
            .map(Vec::len)
    };
    let (_, v) = post(
        &r,
        "/mcp",
        Some(&other),
        &call("dantalion.staged", json!({})),
    )
    .await;
    assert_eq!(mine(&v), Some(1), "{v}");
    let (_, v) = post(&r, "/mcp", Some(tok), &call("dantalion.staged", json!({}))).await;
    assert_eq!(mine(&v), Some(3), "{v}");

    let seqs: Vec<i64> = rows
        .iter()
        .take(2)
        .map(|x| x["seq"].as_i64().unwrap())
        .collect();
    let body = json!({ "seqs": seqs }).to_string();
    let promote = "/p/dantalion/staging/promote";
    assert_eq!(
        r.call("POST", promote, Some(&owner), false, Some(&body))
            .await
            .0,
        403,
        "no csrf"
    );
    let (code, _, text) = r
        .call("POST", promote, Some(&owner), true, Some(&body))
        .await;
    assert_eq!(
        (code, parse(&text)["promoted"].clone()),
        (200, json!(2)),
        "{text}"
    );
    assert_eq!(archived(&r), 2);
    let (_, _, text) = r
        .call("GET", "/p/dantalion/staging", Some(&owner), false, None)
        .await;
    // a3 from the first token and b1 from the second: a person sees every token's rows.
    assert_eq!(parse(&text)["rows"].as_array().unwrap().len(), 2);
}
