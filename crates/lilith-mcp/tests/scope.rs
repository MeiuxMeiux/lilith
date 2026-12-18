//! Token scoping: tools outside the scope are absent and refused; revoked, expired,
//! unknown and demoted-minter tokens are refused live.

mod common;

use common::{ask, names, rig, DAY};
use lilith_mcp::Scope;
use serde_json::json;

#[test]
fn scope_filters_the_list_and_refuses_calls() {
    let r = rig();
    let m = r.mint(&[Scope::UsersView]);
    let s = r.server(&m.token);
    assert_eq!(names(&ask(&s, "tools/list", json!({}))), vec!["users.list"]);
    let call = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {"body": "x"}}),
    );
    assert_eq!(call["error"]["code"], -32602, "{call}");
    assert_eq!(call["error"]["message"], "unknown tool notes.add");
    let users = ask(&s, "tools/call", json!({"name": "users.list"}));
    assert_eq!(users["result"]["isError"], false, "{users}");
    let list = &users["result"]["structuredContent"]["result"]["users"];
    assert_eq!(list.as_array().unwrap().len(), 3);
    let e = r.entries();
    assert_eq!(e[0].outcome, "hidden");
    assert_eq!((e[1].outcome, e[1].token), ("ok", Some(m.id)));
}

#[test]
fn revoked_token_is_refused() {
    let r = rig();
    let m = r.mint(&[Scope::UsersView, Scope::ContentEdit]);
    let s = r.server(&m.token);
    assert_eq!(names(&ask(&s, "tools/list", json!({}))).len(), 2);
    r.revoke(m.id);
    let list = ask(&s, "tools/list", json!({}));
    assert_eq!(list["error"]["code"], -32001, "{list}");
    let call = ask(&s, "tools/call", json!({"name": "users.list"}));
    assert_eq!(call["error"]["code"], -32001, "{call}");
    assert_eq!(r.entries().last().unwrap().outcome, "unauthorized");
}

#[test]
fn expired_and_unknown_tokens_are_refused() {
    let r = rig();
    let m = r.mint(&[Scope::UsersView]);
    for tok in ["", "lat_000000000000_00", "nonsense"] {
        let reply = ask(&r.server(tok), "tools/list", json!({}));
        assert_eq!(reply["error"]["code"], -32001, "{reply}");
    }
    r.clock.advance(DAY);
    let reply = ask(
        &r.server(&m.token),
        "tools/call",
        json!({"name": "users.list"}),
    );
    assert_eq!(reply["error"]["code"], -32001, "{reply}");
}

#[test]
fn needs_human_carries_an_instruction() {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::ContentView]).token);
    let reply = ask(
        &s,
        "tools/call",
        json!({"name": "human.request",
        "arguments": {"topic": "secret"}}),
    );
    let out = &reply["result"]["structuredContent"];
    assert_eq!(out["needs_human"], true, "{reply}");
    assert!(out["instruction"].as_str().unwrap().contains("passkey"));
    let bad = ask(
        &s,
        "tools/call",
        json!({"name": "human.request", "arguments": {}}),
    );
    assert_eq!(bad["result"]["isError"], true, "{bad}");
}

#[test]
fn list_shows_dry_run_on_every_tool() {
    let r = rig();
    let all = [Scope::UsersView, Scope::ContentEdit, Scope::ContentView];
    let reply = ask(&r.server(&r.mint(&all).token), "tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3);
    for t in tools {
        assert_eq!(
            t["inputSchema"]["properties"]["dry_run"]["type"], "boolean",
            "{t}"
        );
    }
}

#[test]
fn audit_entries_never_hold_arguments() {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::ContentEdit]).token);
    ask(
        &s,
        "tools/call",
        json!({"name": "notes.add",
        "arguments": {"body": "lilith-secret-ref:mail.server_token"}}),
    );
    let dump = format!("{:?}", r.entries());
    assert!(!dump.contains("secret-ref"), "{dump}");
    assert!(!dump.contains("lat_"), "{dump}");
}

#[test]
fn demoted_minter_loses_the_tool_live() {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::UsersView, Scope::ContentEdit]).token);
    assert_eq!(names(&ask(&s, "tools/list", json!({}))).len(), 2);
    r.set_role(r.admin, "editor");
    assert_eq!(names(&ask(&s, "tools/list", json!({}))), vec!["notes.add"]);
    let call = ask(&s, "tools/call", json!({"name": "users.list"}));
    assert_eq!(call["error"]["code"], -32602, "{call}");
}
