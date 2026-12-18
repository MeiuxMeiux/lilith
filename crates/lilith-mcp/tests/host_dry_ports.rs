//! SEC-M M6: a dry run hands the plugin tool inert egress and bucket ports. Its calls
//! come back as `intents`, nothing is sent or stored, and its `after_tx` never runs.

mod common;

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use common::ask;
use common::host::host_rig;
use common::host_fx::{handlers, Fixture, MAIL};
use lilith_kernel::mcp::{bind_plugin_tools, KernelAudit};
use lilith_mcp::{Call, Outcome, PluginTool, Registry, Scope, Server, Spec, ToolError};
use lilith_sdk::caps::{CapError, Ctx, HttpRequest};
use lilith_sdk::Plugin;
use lilith_vault::SecretHandle;
use serde_json::{json, Value};
use zeroize::Zeroizing;

/// `mail.ship`: stores a copy in its bucket, then posts it; reports each port's answer.
#[derive(Default)]
struct Ship {
    after: AtomicUsize,
}

fn word(r: Result<(), CapError>) -> String {
    match r {
        Ok(()) => "sent".into(),
        Err(CapError::DryRun(i)) => format!("dry: {i}"),
        Err(e) => format!("backend: {e}"),
    }
}

impl PluginTool<SecretHandle> for Ship {
    fn plugin(&self) -> &str {
        "nocturne-mail"
    }
    fn spec(&self) -> Spec {
        #[rustfmt::skip]
        return Spec { name: "mail.ship".into(), description: "Nocturne ship fixture.".into(), scope: Scope::ContentEdit, caps: vec!["mail:send".into()], mutating: true, input: json!({"type": "object", "properties": {}}) };
    }
    fn call(&self, ctx: &Ctx<'_, SecretHandle>, _c: &Call<'_>) -> Result<Outcome, ToolError> {
        let put = word(ctx.bucket("mail")?.put("out/1.eml", b"hello"));
        let mut req = HttpRequest::get("mail:send", "https://api.mail.example/v1/send?k=1");
        req.method = "POST".into();
        let mut fut = std::pin::pin!(ctx.http(req));
        let sent = match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(r) => word(r.map(|_| ())),
            Poll::Pending => "pending".into(),
        };
        Ok(Outcome::Done(json!({ "put": put, "http": sent })))
    }
    fn after_tx(&self) {
        self.after.fetch_add(1, Ordering::SeqCst);
    }
}

fn result(r: &Value) -> &Value {
    &r["result"]["structuredContent"]
}

#[test]
fn dry_run_records_port_calls_and_sends_nothing() {
    let h = host_rig();
    let ship = Arc::new(Ship::default());
    let mail_sql = "CREATE TABLE IF NOT EXISTS nocturne_mail_items (id INTEGER PRIMARY KEY)";
    let mut sources = h.sources.clone();
    sources[1] = Arc::new(Fixture(MAIL, mail_sql, &["mail.ship"])) as Arc<dyn Plugin>;
    let mut hs = handlers();
    hs.push(ship.clone());
    let mut reg = Registry::kernel().unwrap();
    bind_plugin_tools(&mut reg, &h.plugins, &h.host, &sources, hs).unwrap();
    let tok = Zeroizing::new(h.rig.mint(&[Scope::ContentEdit]).token);
    let audit = Box::new(KernelAudit(h.rig.store.clone()));
    let (st, ag) = (h.rig.store.clone(), h.rig.agents.clone());
    let s = Server::new(reg, st, ag, Box::new(common::Quiet), audit, tok);
    let call = |dry: bool| {
        let args = json!({"name": "mail.ship", "arguments": {"dry_run": dry}});
        ask(&s, "tools/call", args)
    };

    let r = call(true);
    let out = result(&r);
    assert_eq!(out["ok"], true, "{r}");
    assert!(out["result"]["put"]
        .as_str()
        .unwrap()
        .starts_with("dry: put mail/out/1.eml"));
    assert!(out["result"]["http"]
        .as_str()
        .unwrap()
        .starts_with("dry: http POST"));
    #[rustfmt::skip]
    assert_eq!(out["intents"], json!([
        {"kind": "bucket.put", "bucket": "mail", "key": "out/1.eml", "bytes": 5},
        {"kind": "http", "capability": "mail:send", "method": "POST", "url": "https://api.mail.example/v1/send"},
    ]));
    assert_eq!(
        ship.after.load(Ordering::SeqCst),
        0,
        "after_tx never runs on a dry run"
    );

    // Live, the same calls do reach the host ports (which, in this rig, refuse).
    let r = call(false);
    let out = result(&r);
    assert!(
        out["result"]["put"]
            .as_str()
            .unwrap()
            .starts_with("backend:"),
        "{r}"
    );
    assert!(
        out["result"]["http"]
            .as_str()
            .unwrap()
            .starts_with("backend:"),
        "{r}"
    );
    assert!(out.get("intents").is_none(), "no intents on a live call");
    assert_eq!(ship.after.load(Ordering::SeqCst), 1);
}
