//! The plan hash an approval names: SHA-256 over the pinned account, step, method,
//! endpoint, canonical body and cost line.

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::a2p_plan::A2pStep;
use crate::setup_plan::Cost;

/// Body text with object keys sorted at every level, so the hash never depends on
/// serde_json's map order (a `preserve_order` feature anywhere in the build changes it).
fn canon(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{}:{}", Value::from(k.as_str()), canon(&m[k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// Hash of a body as it would be sent, for `account` at `cost`.
pub(crate) fn hash(account: &str, step: A2pStep, body: &Value, cost: Cost) -> String {
    let mut h = Sha256::new();
    let text = canon(body);
    for part in [
        account,
        step.as_str(),
        "POST",
        step.endpoint(),
        text.as_str(),
    ] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    h.update(cost.once_micros.to_be_bytes());
    h.update(cost.month_micros.to_be_bytes());
    hex::encode(h.finalize())
}
