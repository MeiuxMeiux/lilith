//! Request helpers: one `tools/call` or `tools/list` line through the server.

use lilith_mcp::Server;
use serde_json::{json, Value};

/// `tools/call name args` -> the `structuredContent` (or the JSON-RPC error object).
pub fn call(s: &Server, name: &str, args: Value) -> Value {
    let p = json!({"name": name, "arguments": args});
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": p});
    let r: Value = serde_json::from_str(&s.handle(&line.to_string()).unwrap()).unwrap();
    match r.get("error") {
        Some(e) => json!({ "rpc_error": e }),
        None => r["result"]["structuredContent"].clone(),
    }
}

/// The `{"error": ...}` body of a refused call.
pub fn refusal(v: &Value) -> Value {
    let e = v["error"]
        .as_str()
        .unwrap_or_else(|| panic!("not refused: {v}"));
    serde_json::from_str(e.strip_prefix("refused: ").unwrap()).unwrap()
}

/// Tool names from `tools/list`.
pub fn listed(s: &Server) -> Vec<String> {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}});
    let r: Value = serde_json::from_str(&s.handle(&line.to_string()).unwrap()).unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    tools
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}
