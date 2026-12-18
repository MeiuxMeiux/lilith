//! W7-04e: the kernel's bound plugin tool forwards `after_tx` to the plugin tool, once
//! per call, after the transaction closed (the row is already committed when it runs);
//! SEC-M M6: never on a dry run.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::ask;
use common::host::host_rig;
use lilith_kernel::mcp::{bind_plugin_tools, KernelAudit};
use lilith_mcp::{Call, Outcome, PluginTool, Registry, Scope, Server, Spec, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_store::Store;
use lilith_vault::SecretHandle;
use serde_json::json;
use zeroize::Zeroizing;

/// `notes.add` that counts calls and `after_tx` runs, and in `after_tx` records how many
/// notes a fresh read (outside the call's transaction) sees.
struct Counting {
    store: Store,
    calls: AtomicUsize,
    after: AtomicUsize,
    seen: AtomicUsize,
}

impl PluginTool<SecretHandle> for Counting {
    fn plugin(&self) -> &str {
        common::notes::ID
    }
    fn spec(&self) -> Spec {
        Spec {
            name: "notes.add".into(),
            description: "Nocturne notes fixture tool.".into(),
            scope: Scope::ContentEdit,
            caps: vec!["store:own".into()],
            mutating: true,
            input: json!({"type": "object", "properties": {}}),
        }
    }
    fn call(&self, ctx: &Ctx<'_, SecretHandle>, _c: &Call<'_>) -> Result<Outcome, ToolError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        ctx.execute("INSERT INTO nocturne_notes_items (body) VALUES ('n')", &[])?;
        Ok(Outcome::Done(json!({})))
    }
    fn after_tx(&self) {
        self.after.fetch_add(1, Ordering::SeqCst);
        let sql = "SELECT COUNT(*) FROM nocturne_notes_items";
        let n = self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0;
        self.seen.store(n as usize, Ordering::SeqCst);
    }
}

#[test]
fn after_tx_runs_once_per_call_after_commit() {
    let h = host_rig();
    #[rustfmt::skip]
    let tool = Arc::new(Counting { store: h.rig.store.clone(), calls: AtomicUsize::new(0), after: AtomicUsize::new(0), seen: AtomicUsize::new(0) });
    let peek = common::host_fx::handlers().pop().unwrap();
    let mut reg = Registry::kernel().unwrap();
    let handlers: Vec<Arc<dyn PluginTool<SecretHandle>>> = vec![tool.clone(), peek];
    bind_plugin_tools(&mut reg, &h.plugins, &h.host, &h.sources, handlers).unwrap();
    let tok = Zeroizing::new(h.rig.mint(&[Scope::ContentEdit]).token);
    let audit = Box::new(KernelAudit(h.rig.store.clone()));
    let s = Server::new(
        reg,
        h.rig.store.clone(),
        h.rig.agents.clone(),
        Box::new(common::Quiet),
        audit,
        tok,
    );
    let r = ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let counts = |t: &Counting| [&t.calls, &t.after, &t.seen].map(|a| a.load(Ordering::SeqCst));
    assert_eq!(counts(&tool), [1, 1, 1], "once, and the row was committed");
    ask(
        &s,
        "tools/call",
        json!({"name": "notes.add", "arguments": {"dry_run": true}}),
    );
    assert_eq!(counts(&tool), [2, 1, 1], "SEC-M M6: never after a dry run");
    assert_eq!(h.notes_count(), 1);
}
