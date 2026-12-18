//! `tools/call`: gate, run inside one transaction (always rolled back on dry run; see
//! `run.rs`), audit. A committed call's row is written inside its transaction.

use serde_json::{json, Map, Value};

use super::{Entry, Gate, Server};
use crate::rpc;
use crate::tool::{Call, Intent, Outcome, ToolError};

type Reply = Result<Value, (i64, String)>;

impl Server {
    pub(super) fn call(&self, mut params: Map<String, Value>) -> Reply {
        let bad = |m: &str| Err((rpc::INVALID_PARAMS, m.to_string()));
        let Some(Value::String(name)) = params.remove("name") else {
            return bad("name must be a string");
        };
        let mut args = match params.remove("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(a)) => a,
            Some(_) => return bad("arguments must be an object"),
        };
        let dry_run = match args.remove("dry_run") {
            None => false,
            Some(Value::Bool(b)) => b,
            Some(_) => return bad("dry_run must be a boolean"),
        };
        let mut entry = Entry {
            token: None,
            tool: name.clone(),
            scope: None,
            dry_run,
            outcome: "hidden",
            request: self.origin.0.clone(),
            ip: self.origin.1.clone(),
        };
        // Unknown and not-granted look the same: a tool outside the scope does not exist.
        let unknown = (rpc::INVALID_PARAMS, format!("unknown tool {name}"));
        let Some(tool) = self.reg.get(&name).cloned() else {
            return self.audited(&entry, Err(unknown));
        };
        let scope = tool.spec().scope;
        entry.scope = Some(scope);
        let principal = match self.gate(scope)? {
            Gate::Pass(p) => p,
            Gate::Hidden => return self.audited(&entry, Err(unknown)),
            Gate::Refused(m) => {
                entry.outcome = "unauthorized";
                return self.audited(&entry, Err((rpc::UNAUTHORIZED, m)));
            }
        };
        entry.token = Some(principal.token);
        let call = Call {
            principal: &principal,
            args: &args,
            dry_run,
        };
        let ran = self.run(&tool, &call, &entry);
        let after = tool.after_tx(dry_run);
        let intents = if dry_run {
            tool.dry_intents().iter().map(intent_json).collect()
        } else {
            Vec::new()
        };
        let internal = |m: String| Err((rpc::INTERNAL, format!("audit: {m}")));
        let (ran, in_tx) = match ran {
            Ok(r) => r,
            Err(m) => {
                entry.outcome = "tool_error";
                return self.audited(&entry, internal(m));
            }
        };
        if let Err(m) = after {
            // Post-commit flush failed: a second row records it (the first committed).
            entry.outcome = "tool_error";
            return self.audited(&entry, internal(m));
        }
        let (outcome, mut structured) = match ran {
            Ok(Outcome::Done(v)) => ("ok", json!({"ok": true, "dry_run": dry_run, "result": v})),
            Ok(Outcome::NeedsHuman(i)) => (
                "needs_human",
                json!({"needs_human": true, "instruction": i, "dry_run": dry_run}),
            ),
            Err(ToolError::Store(e)) => {
                entry.outcome = "tool_error";
                return self.audited(&entry, Err((rpc::INTERNAL, format!("store: {e}"))));
            }
            Err(e) => ("tool_error", json!({"ok": false, "error": e.to_string()})),
        };
        if !intents.is_empty() {
            structured["intents"] = Value::Array(intents);
        }
        entry.outcome = outcome;
        let result = json!({
            "content": [{"type": "text", "text": structured.to_string()}],
            "structuredContent": structured,
            "isError": outcome == "tool_error",
        });
        match in_tx {
            true => Ok(result),
            false => self.audited(&entry, Ok(result)),
        }
    }

    /// Record `e`; an audit failure turns the reply into an internal error.
    pub(super) fn audited(&self, e: &Entry, reply: Reply) -> Reply {
        match self.audit.record(e) {
            Ok(()) => reply,
            Err(m) => Err((rpc::INTERNAL, format!("audit: {m}"))),
        }
    }
}

/// One recorded dry-run intent as the agent sees it.
fn intent_json(i: &Intent) -> Value {
    match i {
        #[rustfmt::skip]
        Intent::Http { capability, method, url } => json!({"kind": "http", "capability": capability, "method": method, "url": url}),
        #[rustfmt::skip]
        Intent::Put { bucket, key, bytes } => json!({"kind": "bucket.put", "bucket": bucket, "key": key, "bytes": bytes}),
        Intent::Get { bucket, key } => json!({"kind": "bucket.get", "bucket": bucket, "key": key}),
        Intent::Head { bucket, key } => {
            json!({"kind": "bucket.head", "bucket": bucket, "key": key})
        }
    }
}
