//! SEC-ML: M3 mutating tools need a write-class scope, M4 tool caps must be granted
//! by the plugin manifest, M9 internal errors are generic (M11: tests/low_cache.rs).

mod common;

use std::sync::Arc;

use common::host::host_rig;
use common::host_fx::handlers;
use common::{ask, notes, rig};
use lilith_kernel::mcp::{bind_plugin_tools, BindError};
use lilith_mcp::{Call, Outcome, PluginTool, RegError, Registry, Scope, Spec, Tool, ToolError};
use lilith_sdk::caps::Ctx;
use lilith_store::Conn;
use lilith_vault::SecretHandle;
use serde_json::{json, Value};

/// A notes-plugin tool with a chosen scope, caps and mutating flag.
struct Probe(Scope, &'static str, bool);

fn probe_spec(p: &Probe) -> Spec {
    #[rustfmt::skip]
    return Spec { name: "notes.add".into(), description: "Nocturne probe.".into(), scope: p.0, caps: vec![p.1.into()], mutating: p.2, input: json!({"type": "object", "properties": {}}) };
}

impl PluginTool<SecretHandle> for Probe {
    fn plugin(&self) -> &str {
        notes::ID
    }
    fn spec(&self) -> Spec {
        probe_spec(self)
    }
    fn call(&self, _ctx: &Ctx<'_, SecretHandle>, _c: &Call<'_>) -> Result<Outcome, ToolError> {
        Ok(Outcome::Done(json!({})))
    }
}

impl Tool for Probe {
    fn spec(&self) -> Spec {
        probe_spec(self)
    }
    fn call(&self, _c: &Conn<'_>, _call: &Call<'_>) -> Result<Outcome, ToolError> {
        match self.1 {
            "panic" => panic!("SELECT secret_detail FROM nocturne"),
            _ => Err(ToolError::Store(lilith_store::Error::Refused(
                "no such column: secret_detail".into(),
            ))),
        }
    }
}

fn bind_with(probe: Probe) -> Result<(), BindError> {
    let h = host_rig();
    let mut reg = Registry::kernel().unwrap();
    let mut tools = handlers();
    tools[0] = Arc::new(probe);
    bind_plugin_tools(&mut reg, &h.plugins, &h.host, &h.sources, tools)
}

#[test]
fn mutating_tool_on_a_view_scope_is_refused() {
    let mut reg = Registry::default();
    let err = reg.add(Arc::new(Probe(Scope::ContentView, "store:write", true)));
    let want = RegError::ReadScope {
        tool: "notes.add".into(),
        scope: "content.view".into(),
    };
    assert_eq!(err, Err(want));
    let bound = bind_with(Probe(Scope::UsersView, "store:write", true));
    assert!(matches!(
        bound,
        Err(BindError::Reg(RegError::ReadScope { .. }))
    ));
    // Read-only on a view scope and mutating on an edit scope both register.
    assert!(reg
        .add(Arc::new(Probe(Scope::ContentView, "store:read", false)))
        .is_ok());
    assert!(bind_with(Probe(Scope::ContentPublish, "store:write", true)).is_ok());
}

#[test]
fn tool_cap_outside_the_manifest_grants_is_refused() {
    let err = bind_with(Probe(Scope::ContentEdit, "mail:send", true)).unwrap_err();
    let msg = err.to_string();
    assert!(
        matches!(&err, BindError::CapNotGranted { cap, .. } if cap == "mail:send"),
        "{msg}"
    );
    assert!(
        msg.contains("mail:send") && msg.contains(notes::ID),
        "{msg}"
    );
    // store:read/store:write sit under the manifest's store:own.
    assert!(bind_with(Probe(Scope::ContentEdit, "store:read", true)).is_ok());
}

fn internal_reply(kind: &'static str) -> (Value, String) {
    let r = rig();
    let m = r.mint(&[Scope::ContentEdit]);
    let mut reg = Registry::default();
    reg.add(Arc::new(Probe(Scope::ContentEdit, kind, true)))
        .unwrap();
    let s = r
        .server_with(reg, &m.token)
        .with_origin(Some("req-7".into()), None);
    let v = ask(&s, "tools/call", json!({"name": "notes.add"}));
    (v.clone(), v.to_string())
}

#[test]
fn internal_errors_and_panics_are_generic_with_the_request_id() {
    for kind in ["store", "panic"] {
        let (v, text) = internal_reply(kind);
        assert_eq!(v["error"]["code"], -32603, "{text}");
        assert_eq!(v["error"]["message"], "internal", "{text}");
        let data = &v["error"]["data"];
        assert_eq!(
            *data,
            json!({"error": "internal", "request": "req-7"}),
            "{text}"
        );
        for leak in ["secret_detail", "SELECT", "store:", "panic"] {
            assert!(!text.contains(leak), "{kind} leaked {leak}: {text}");
        }
    }
}
