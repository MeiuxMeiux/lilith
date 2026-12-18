//! Structural JSON redaction for `doctor bundle` (keeps the JSON valid).

use super::{fp_key, last4, line, secret_key, text, MARK};

/// Redact a JSON value structurally (stays valid JSON): string values pass [`text`], and
/// any value under a secret-looking key becomes [`MARK`].
pub fn value(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value as V;
    match v {
        V::String(s) => V::String(text(s)),
        V::Array(a) => V::Array(a.iter().map(value).collect()),
        V::Object(m) => V::Object(
            m.iter()
                .map(|(k, v)| match v {
                    V::String(s) if fp_key(k) => (line(k), V::String(last4(s))),
                    V::Null => (line(k), V::Null),
                    _ if secret_key(k) => (line(k), V::String(MARK.into())),
                    _ => (line(k), value(v)),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}
