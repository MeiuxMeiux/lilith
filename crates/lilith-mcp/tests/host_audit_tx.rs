//! SEC-M M7: a committed call's `mcp.call` row is appended inside the call's write
//! transaction. Effect and row commit together; if the in-tx append fails, the effect
//! rolls back too (fail closed). Rows carry the request id and the IP hash.

mod common;

use common::ask;
use common::host::host_rig;
use lilith_kernel::mcp::KernelAudit;
use lilith_mcp::{Audit, Entry, Scope, Server};
use lilith_store::Conn;
use serde_json::{json, Value};
use zeroize::Zeroizing;

/// Writes the real row on the call's transaction, then fails: the commit never happens.
struct FailAfterRow(KernelAudit);

impl Audit for FailAfterRow {
    fn record(&self, e: &Entry) -> Result<(), String> {
        self.0.record(e)
    }
    fn record_on(&self, c: &Conn<'_>, e: &Entry) -> Result<(), String> {
        self.0.record_on(c, e)?;
        Err("disk full".into())
    }
}

fn add(s: &Server, dry: bool) -> Value {
    let args = json!({"name": "notes.add", "arguments": {"dry_run": dry}});
    ask(s, "tools/call", args)
}

fn calls(rows: &[(String, String, String, String)]) -> Vec<String> {
    rows.iter()
        .filter(|r| r.1 == "mcp.call")
        .map(|r| r.3.clone())
        .collect()
}

#[test]
fn effect_and_row_commit_together_with_origin() {
    let h = host_rig();
    let tok = h.rig.mint(&[Scope::ContentEdit]).token;
    let req = "0f8fad5b-d9cb-469f-a165-70867728950e";
    let s = h
        .server(&tok)
        .with_origin(Some(req.into()), Some("ab12".into()));
    assert_eq!(add(&s, false)["result"]["isError"], false);
    assert_eq!(h.notes_count(), 1);
    let rows = calls(&h.audit_rows());
    assert_eq!(rows.len(), 1, "exactly one row for the committed call");
    let d: Value = serde_json::from_str(&rows[0]).unwrap();
    assert_eq!(d["outcome"], "ok");
    assert_eq!(d["request"], req);
    assert_eq!(d["ip"], "ab12");
    // Dry run: rolled back, audited after the transaction, still one row.
    add(&s, true);
    let rows = calls(&h.audit_rows());
    assert_eq!(rows.len(), 2);
    assert_eq!(h.notes_count(), 1);
    assert!(rows[1].contains("\"dry_run\":true"), "{}", rows[1]);
    assert!(lilith_kernel::audit::verify(&h.rig.store).is_ok());
}

#[test]
fn failed_in_tx_append_rolls_the_effect_back() {
    let h = host_rig();
    let tok = Zeroizing::new(h.rig.mint(&[Scope::ContentEdit]).token);
    let audit = Box::new(FailAfterRow(KernelAudit(h.rig.store.clone())));
    let (st, ag) = (h.rig.store.clone(), h.rig.agents.clone());
    let s = Server::new(h.registry(), st, ag, Box::new(common::Quiet), audit, tok);
    let r = add(&s, false);
    assert_eq!(r["error"]["code"], -32603, "internal error: {r}");
    // SEC-ML M9: the agent gets `internal` only; the detail stays server-side.
    assert_eq!(r["error"]["message"], "internal", "{r}");
    assert!(!r.to_string().contains("disk full"), "{r}");
    assert_eq!(h.notes_count(), 0, "no effect without its row");
    let rows = calls(&h.audit_rows());
    assert_eq!(
        rows.len(),
        1,
        "only the after-the-fact failure row: {rows:?}"
    );
    assert!(
        rows[0].contains("\"outcome\":\"tool_error\""),
        "{}",
        rows[0]
    );
}
