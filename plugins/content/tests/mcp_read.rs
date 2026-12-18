//! W7-04d read side: scope hides tools, view lists/gets but cannot save, every call is
//! one `mcp.call` audit row without its arguments.

mod mcp_rig;

use mcp_rig as rig;

use lilith_kernel::mcp::ACTION;
use lilith_mcp::Scope;
use lilith_plugin_content::Content;
use lilith_sdk::Plugin;
use rig::ask::{call, listed, refusal};
use serde_json::json;

const PAGES: [&str; 4] = [
    "pages.get",
    "pages.list",
    "pages.save_blocks",
    "pages.set_status",
];

fn pages(names: Vec<String>) -> Vec<String> {
    names
        .into_iter()
        .filter(|n| n.starts_with("pages."))
        .collect()
}

#[test]
fn descriptors_match_handlers() {
    let mut d: Vec<String> = Content::default()
        .mcp_tools()
        .into_iter()
        .map(|t| t.name)
        .collect();
    d.sort();
    assert_eq!(d, PAGES);
}

#[test]
fn tools_without_their_scope_are_hidden() {
    let r = rig::rig();
    let id = r.page("about").id;
    let s = r.server(&[Scope::UsersView]);
    assert!(pages(listed(&s)).is_empty());
    let got = call(&s, "pages.get", json!({"id": id}));
    let msg = got["rpc_error"]["message"].as_str().unwrap();
    assert_eq!(msg, "unknown tool pages.get");
    let view = r.server(&[Scope::ContentView]);
    assert_eq!(pages(listed(&view)), ["pages.get", "pages.list"]);
    let all = r.server(&[
        Scope::ContentView,
        Scope::ContentEdit,
        Scope::ContentPublish,
    ]);
    assert_eq!(pages(listed(&all)), PAGES);
}

#[test]
fn view_token_lists_and_gets_but_cannot_save() {
    let r = rig::rig();
    let about = r.page("about");
    let kid = r.tree.create(
        Some(&about.id),
        lilith_plugin_content::Kind::Page,
        "team",
        "Team",
    );
    kid.unwrap();
    r.page("contact");
    let s = r.server(&[Scope::ContentView]);
    let root = call(&s, "pages.list", json!({}));
    let rows = root["result"]["pages"].as_array().unwrap();
    let slugs: Vec<&str> = rows.iter().map(|p| p["slug"].as_str().unwrap()).collect();
    assert_eq!(slugs, ["about", "contact"]);
    assert_eq!(rows[0]["children"], 1);
    let sub = call(&s, "pages.list", json!({"parent": about.id}));
    assert_eq!(sub["result"]["pages"][0]["slug"], "team");
    let missing = call(&s, "pages.list", json!({"parent": "nope"}));
    assert_eq!(refusal(&missing)["error"], "unknown_page");
    let got = call(&s, "pages.get", json!({"id": about.id}));
    assert_eq!(got["result"]["node"]["slug"], "about");
    assert_eq!(got["result"]["rev"], 0);
    assert_eq!(got["result"]["blocks"], json!([]));
    let save = json!({"id": about.id, "base_rev": 0, "blocks": []});
    let no = call(&s, "pages.save_blocks", save);
    assert!(no["rpc_error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown tool"));
    assert_eq!(r.revs(&about.id), 0);
}

#[test]
fn each_call_is_one_audit_row_without_args() {
    let r = rig::rig();
    let id = r.page("about").id;
    let s = r.server(&[Scope::ContentView, Scope::ContentEdit]);
    let before = r.audit_rows().len();
    let marker = "nocturne-arg-marker";
    let blocks = json!([{"kind": "heading", "level": 2, "text": marker}]);
    call(&s, "pages.get", json!({"id": id}));
    call(
        &s,
        "pages.save_blocks",
        json!({"id": id, "base_rev": 0, "blocks": blocks, "dry_run": true}),
    );
    call(
        &s,
        "pages.save_blocks",
        json!({"id": id, "base_rev": 0, "blocks": blocks}),
    );
    call(&s, "pages.set_status", json!({"id": id, "to": "published"}));
    let rows = r.audit_rows();
    let mcp: Vec<_> = rows[before..].iter().filter(|r| r.1 == ACTION).collect();
    let targets: Vec<&str> = mcp.iter().map(|r| r.2.as_str()).collect();
    #[rustfmt::skip]
    assert_eq!(targets, ["tool:pages.get", "tool:pages.save_blocks", "tool:pages.save_blocks", "tool:pages.set_status"]);
    assert!(mcp[1].3.contains("\"dry_run\":true"), "{}", mcp[1].3);
    assert!(mcp[3].3.contains("\"outcome\":\"hidden\""), "{}", mcp[3].3);
    assert!(rows
        .iter()
        .all(|r| !r.3.contains(marker) && !r.3.contains(&id)));
}
