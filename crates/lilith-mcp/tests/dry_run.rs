//! dry_run on a mutating tool changes nothing: whole-database hash before and after.

mod common;

use common::{ask, rig};
use lilith_mcp::Scope;
use rusqlite::types::ValueRef;
use serde_json::json;
use sha2::{Digest, Sha256};

/// SHA-256 over every row of every table, in a stable order.
fn db_hash(path: &std::path::Path) -> String {
    let c = rusqlite::Connection::open(path).unwrap();
    let mut tables: Vec<String> = c
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    tables.sort();
    let mut h = Sha256::new();
    for t in tables {
        h.update(t.as_bytes());
        let mut st = c
            .prepare(&format!("SELECT * FROM \"{t}\" ORDER BY 1"))
            .unwrap();
        let n = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for i in 0..n {
                let cell = match row.get_ref(i).unwrap() {
                    ValueRef::Null => "N".to_string(),
                    ValueRef::Integer(v) => format!("I{v}"),
                    ValueRef::Real(v) => format!("R{v}"),
                    ValueRef::Text(v) => format!("T{}", String::from_utf8_lossy(v)),
                    ValueRef::Blob(v) => format!("B{v:?}"),
                };
                h.update(cell.as_bytes());
                h.update([0]);
            }
        }
    }
    format!("{:x}", h.finalize())
}

#[test]
fn dry_run_changes_nothing_and_real_run_does() {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::ContentEdit]).token);
    // Warm up: the first verify stamps last_used/last_audit; the clock then stands still.
    ask(&s, "tools/list", json!({}));
    let before = db_hash(&r.path);
    let args = json!({"name": "notes.add", "arguments": {"body": "moonrise", "dry_run": true}});
    let dry = ask(&s, "tools/call", args);
    let out = &dry["result"]["structuredContent"];
    assert_eq!(
        (out["ok"].clone(), out["dry_run"].clone()),
        (json!(true), json!(true)),
        "{dry}"
    );
    assert_eq!(out["result"]["count"], 1, "the tool saw its own write");
    assert_eq!(db_hash(&r.path), before, "dry run changed the store");
    let real = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {"body": "moonrise"}}),
    );
    assert_eq!(
        real["result"]["structuredContent"]["dry_run"], false,
        "{real}"
    );
    assert_ne!(db_hash(&r.path), before, "real run wrote nothing");
    let e = r.entries();
    assert_eq!((e[0].dry_run, e[1].dry_run), (true, false));
}

#[test]
fn failed_mutation_rolls_back_and_bad_dry_run_is_refused() {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::ContentEdit]).token);
    ask(&s, "tools/list", json!({}));
    let before = db_hash(&r.path);
    let bad = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {"body": 7}}),
    );
    assert_eq!(bad["result"]["isError"], true, "{bad}");
    let odd = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add",
        "arguments": {"body": "x", "dry_run": "yes"}}),
    );
    assert_eq!(odd["error"]["code"], -32602, "{odd}");
    assert_eq!(db_hash(&r.path), before);
}
