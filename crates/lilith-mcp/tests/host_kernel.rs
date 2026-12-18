//! Kernel host wiring: every call is one `mcp.call` row on the real hash chain (verify
//! passes), and plugin tools reach the database only through their `caps::Ctx`.

mod common;

use common::ask;
use common::host::host_rig;
use lilith_kernel::audit::{self, Verdict};
use lilith_kernel::mcp::ACTION;
use lilith_mcp::Scope;
use lilith_sdk::caps::DENIED_ACTION;
use serde_json::json;

fn intact(h: &common::host::HostRig) -> i64 {
    match audit::verify(&h.rig.store).unwrap() {
        Verdict::Intact { rows, .. } => rows,
        b @ Verdict::Broken { .. } => panic!("chain broken: {b:?}"),
    }
}

#[test]
fn each_call_appends_one_chained_entry_without_arguments() {
    let h = host_rig();
    let s = h.server(
        &h.rig
            .mint(&[Scope::ContentView, Scope::ContentEdit, Scope::UsersView])
            .token,
    );
    let before = intact(&h);
    let calls = [
        json!({"name": "users.list", "arguments": {}}),
        json!({"name": "human.request", "arguments": {"topic": "secret"}}),
        json!({"name": "notes.add", "arguments": {"dry_run": true}}),
        json!({"name": "notes.add", "arguments": {"note": "nocturne-arg-marker"}}),
        json!({"name": "no.such.tool", "arguments": {}}),
    ];
    for (i, c) in calls.iter().enumerate() {
        ask(&s, "tools/call", c.clone());
        assert_eq!(intact(&h), before + i as i64 + 1, "call {i}");
    }
    let rows = h.audit_rows();
    let mcp: Vec<_> = rows.iter().filter(|r| r.1 == ACTION).collect();
    assert_eq!(mcp.len(), calls.len());
    let targets: Vec<&str> = mcp.iter().map(|r| r.2.as_str()).collect();
    assert_eq!(
        targets,
        [
            "tool:users.list",
            "tool:human.request",
            "tool:notes.add",
            "tool:notes.add",
            "tool:no.such.tool"
        ]
    );
    assert!(mcp[0].0.starts_with("agent:") && mcp[0].0 != "agent:unverified");
    assert!(
        mcp[1].3.contains("\"outcome\":\"needs_human\""),
        "{}",
        mcp[1].3
    );
    assert!(mcp[2].3.contains("\"dry_run\":true"), "{}", mcp[2].3);
    assert!(mcp[4].3.contains("\"outcome\":\"hidden\""), "{}", mcp[4].3);
    assert!(rows.iter().all(|r| !r.3.contains("nocturne-arg-marker")));
    // Dry run rolled back the Ctx write; the real run kept it.
    assert_eq!(h.notes_count(), 1);
}

#[test]
fn plugin_tool_reaching_another_plugins_table_is_refused_through_ctx() {
    let h = host_rig();
    let s = h.server(&h.rig.mint(&[Scope::ContentEdit]).token);
    for dry_run in [false, true] {
        let r = ask(
            &s,
            "tools/call",
            json!({"name": "notes.peek", "arguments": {"dry_run": dry_run}}),
        );
        let res = &r["result"];
        assert_eq!(res["isError"], true, "{r}");
        let err = res["structuredContent"]["error"].as_str().unwrap();
        assert!(err.contains("table access refused"), "{err}");
    }
    // The denial rows survived the call's transaction (and the dry run's rollback).
    let rows = h.audit_rows();
    let denied: Vec<_> = rows.iter().filter(|r| r.1 == DENIED_ACTION).collect();
    assert_eq!(denied.len(), 2, "{rows:?}");
    assert!(denied
        .iter()
        .all(|r| r.0 == "plugin:nocturne-notes" && r.2.starts_with("table:")));
    let outcomes: Vec<_> = rows
        .iter()
        .filter(|r| r.1 == ACTION)
        .map(|r| &r.3)
        .collect();
    assert!(
        outcomes.iter().all(|d| d.contains("tool_error")),
        "{outcomes:?}"
    );
    intact(&h);
}

#[test]
fn disabled_plugin_tool_is_inert() {
    let h = host_rig();
    let s = h.server(&h.rig.mint(&[Scope::ContentEdit]).token);
    h.plugins.disable(common::notes::ID).unwrap();
    let r = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {}}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert_eq!(h.notes_count(), 0);
}
