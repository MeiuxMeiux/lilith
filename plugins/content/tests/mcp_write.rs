//! W7-04d write side: edit saves (author = agent token), dry run leaves revisions
//! unchanged, stale/bad_block/caps refusals, publish needs content.publish.

mod mcp_rig;

use mcp_rig as rig;

use lilith_mcp::Scope;
use rig::ask::{call, refusal};
use serde_json::{json, Value};

fn heading(text: &str) -> Value {
    json!({"kind": "heading", "level": 2, "text": text})
}

fn save(id: &str, base: i64, blocks: Value) -> Value {
    json!({"id": id, "base_rev": base, "blocks": blocks})
}

#[test]
fn edit_saves_and_dry_run_changes_nothing() {
    let r = rig::rig();
    let id = r.page("about").id;
    let minted = r.mint(&[Scope::ContentEdit, Scope::ContentView]);
    let s = r.server_with(&minted);
    let mut dry = save(&id, 0, json!([heading("Dusk")]));
    dry["dry_run"] = json!(true);
    let d = call(&s, "pages.save_blocks", dry);
    assert_eq!(
        (d["ok"].clone(), d["dry_run"].clone()),
        (json!(true), json!(true))
    );
    assert_eq!(r.revs(&id), 0);
    let ok = call(
        &s,
        "pages.save_blocks",
        save(&id, 0, json!([heading("Dusk")])),
    );
    assert_eq!(ok["result"]["rev"], 1, "{ok}");
    let got = call(&s, "pages.get", json!({"id": id}));
    assert_eq!(got["result"]["rev"], 1);
    assert_eq!(got["result"]["blocks"][0]["text"], "Dusk");
    let sql = "SELECT author FROM content_revisions WHERE node_id = ?1";
    let (author,): (String,) = r.store.read(|c| c.one(sql, [&id])).unwrap();
    assert_eq!(author, format!("agent:{}", minted.id));
}

#[test]
fn stale_bad_block_and_caps_are_refused() {
    let r = rig::rig();
    let id = r.page("about").id;
    let s = r.server(&[Scope::ContentEdit]);
    call(
        &s,
        "pages.save_blocks",
        save(&id, 0, json!([heading("One")])),
    );
    let stale = call(
        &s,
        "pages.save_blocks",
        save(&id, 0, json!([heading("Two")])),
    );
    assert_eq!(refusal(&stale), json!({"error": "stale", "current": 1}));
    let bad = json!([heading("ok"), {"kind": "marquee"}]);
    let b = call(&s, "pages.save_blocks", save(&id, 1, bad));
    assert_eq!(
        refusal(&b),
        json!({"error": "bad_block", "index": 1, "reason": "malformed"})
    );
    let nested = json!([{"kind": "columns", "columns": [[heading("a")], [{"kind": "x"}]]}]);
    let n = call(&s, "pages.save_blocks", save(&id, 1, nested));
    assert_eq!(refusal(&n)["reason"], "unrenderable");
    let many: Vec<Value> = (0..201).map(|i| heading(&i.to_string())).collect();
    let m = call(&s, "pages.save_blocks", save(&id, 1, json!(many)));
    assert_eq!(refusal(&m)["error"], "too_many_blocks");
    let big = json!([heading(&"x".repeat(262_144))]);
    assert_eq!(
        refusal(&call(&s, "pages.save_blocks", save(&id, 1, big)))["error"],
        "too_large"
    );
    let at_cap: Vec<Value> = (0..200).map(|i| heading(&i.to_string())).collect();
    let fits = call(&s, "pages.save_blocks", save(&id, 1, json!(at_cap)));
    assert_eq!(fits["result"]["rev"], 2, "{fits}");
    let gone = call(&s, "pages.save_blocks", save("nope", 0, json!([])));
    assert_eq!(refusal(&gone)["error"], "unknown_page");
    assert_eq!(r.revs(&id), 2);
}

#[test]
fn publish_needs_content_publish_and_follows_transitions() {
    let r = rig::rig();
    let id = r.page("about").id;
    let edit = r.server(&[Scope::ContentEdit]);
    let hidden = call(
        &edit,
        "pages.set_status",
        json!({"id": id, "to": "published"}),
    );
    assert!(hidden["rpc_error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown tool"));
    let s = r.server(&[Scope::ContentPublish]);
    let to = |to: &str, at: Option<i64>| {
        call(
            &s,
            "pages.set_status",
            json!({"id": id, "to": to, "at_ms": at}),
        )
    };
    assert_eq!(refusal(&to("archived", None))["error"], "bad_status");
    assert_eq!(refusal(&to("scheduled", None))["error"], "bad_at");
    assert_eq!(
        refusal(&to("scheduled", Some(rig::T0 - 1)))["error"],
        "bad_at"
    );
    assert_eq!(
        refusal(&to("published", Some(rig::T0 + 1)))["error"],
        "bad_at"
    );
    let sch = to("scheduled", Some(rig::T0 + 60_000));
    assert_eq!(sch["result"]["status"], "scheduled", "{sch}");
    assert_eq!(sch["result"]["publish_at"], rig::T0 + 60_000);
    let dry = json!({"id": id, "to": "published", "dry_run": true});
    assert_eq!(
        call(&s, "pages.set_status", dry)["result"]["status"],
        "published"
    );
    assert_eq!(r.tree.get(&id).unwrap().status.as_str(), "scheduled");
    assert_eq!(to("published", None)["result"]["published_at"], rig::T0);
    let again = to("published", None);
    #[rustfmt::skip]
    assert_eq!(refusal(&again), json!({"error": "bad_transition", "from": "published", "to": "published"}));
    assert_eq!(to("draft", None)["result"]["status"], "draft");
}
