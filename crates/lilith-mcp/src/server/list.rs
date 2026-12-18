//! `tools/list`: only tools whose scope the token covers, each with `dry_run`.

use std::collections::BTreeMap;

use lilith_auth::agent::Scope;
use serde_json::{json, Map, Value};

use super::{Gate, Server};
use crate::rpc;

impl Server {
    /// Tools whose scope the token covers, each scope verified once per request.
    pub(super) fn list(&self) -> Result<Value, (i64, String)> {
        let mut seen: BTreeMap<Scope, bool> = BTreeMap::new();
        let mut tools = Vec::new();
        for s in self.reg.specs() {
            let visible = match seen.get(&s.scope) {
                Some(v) => *v,
                None => match self.gate(s.scope)? {
                    Gate::Refused(m) => return Err((rpc::UNAUTHORIZED, m)),
                    g => *seen.entry(s.scope).or_insert(matches!(g, Gate::Pass(_))),
                },
            };
            if visible {
                tools.push(json!({
                    "name": s.name,
                    "description": s.description,
                    "inputSchema": with_dry_run(s.input),
                    "annotations": {"readOnlyHint": !s.mutating}
                }));
            }
        }
        Ok(json!({ "tools": tools }))
    }
}

/// The tool's schema plus the `dry_run` flag every tool takes.
fn with_dry_run(mut input: Value) -> Value {
    if let Some(o) = input.as_object_mut() {
        let props = o
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(p) = props.as_object_mut() {
            p.insert(
                "dry_run".into(),
                json!({"type": "boolean", "default": false,
                       "description": "Run without changing anything."}),
            );
        }
    }
    input
}
