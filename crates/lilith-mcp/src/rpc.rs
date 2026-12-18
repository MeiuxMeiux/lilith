//! JSON-RPC 2.0 framing: parse one line into a request, build responses.

use serde_json::{json, Map, Value};

/// Longest accepted line (one message), in bytes.
pub const MAX_LINE: usize = 1 << 20;

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL: i64 = -32603;
/// Token missing, invalid, revoked or expired.
pub const UNAUTHORIZED: i64 = -32001;

/// A parsed request. `id: None` is a notification (no response is sent).
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: Option<Value>,
    pub method: String,
    pub params: Map<String, Value>,
}

/// A JSON-RPC error with the id to answer (null when unknown).
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub id: Value,
    pub code: i64,
    pub message: String,
}

impl RpcError {
    pub fn new(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            id,
            code,
            message: message.into(),
        }
    }
}

/// Parse one line. Batches are refused (MCP dropped them); ids must be strings or numbers.
pub fn parse(line: &str) -> Result<Request, RpcError> {
    if line.len() > MAX_LINE {
        return Err(RpcError::new(Value::Null, INVALID_REQUEST, "line too long"));
    }
    let v: Value = serde_json::from_str(line)
        .map_err(|_| RpcError::new(Value::Null, PARSE_ERROR, "parse error"))?;
    let Value::Object(mut o) = v else {
        return Err(RpcError::new(Value::Null, INVALID_REQUEST, "not an object"));
    };
    let id = match o.remove("id") {
        None => None,
        Some(id @ (Value::String(_) | Value::Number(_))) => Some(id),
        Some(_) => return Err(RpcError::new(Value::Null, INVALID_REQUEST, "bad id")),
    };
    let bad = |m: &str| RpcError::new(id.clone().unwrap_or(Value::Null), INVALID_REQUEST, m);
    if o.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(bad("jsonrpc must be \"2.0\""));
    }
    let method = match o.remove("method") {
        Some(Value::String(m)) => m,
        _ => return Err(bad("method must be a string")),
    };
    let params = match o.remove("params") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(p)) => p,
        Some(_) => return Err(bad("params must be an object")),
    };
    Ok(Request { id, method, params })
}

/// A success response line.
pub fn ok(id: Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// An error response line.
pub fn err(e: &RpcError) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": e.id,
        "error": {"code": e.code, "message": e.message}
    })
    .to_string()
}
