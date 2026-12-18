//! BETA-PL-01: a settings save is one `plugin.settings` audit row in the save's own
//! transaction, naming the changed KEYS only (dotted paths), never a value.

use std::collections::BTreeSet;

use lilith_store::{Conn, Result};
use serde_json::{json, Value};

use super::db;

/// Save `clean` as the next revision and append its audit row on the same connection;
/// returns the new revision number.
pub fn save(c: &Conn<'_>, plugin: &str, clean: &Value, by: &str) -> Result<i64> {
    let old = db::latest(c, plugin)?
        .and_then(|r| serde_json::from_str::<Value>(&r.0).ok())
        .unwrap_or_else(|| json!({}));
    let rev = db::insert(c, plugin, &clean.to_string(), by)?;
    let mut keys = BTreeSet::new();
    changed(&old, clean, "", &mut keys);
    let data = json!({ "rev": rev, "keys": keys }).to_string();
    crate::audit::append_on(c, by, "plugin.settings", plugin, &data)?;
    Ok(rev)
}

/// Collect the dotted paths whose value differs between `a` and `b` (objects recurse, a
/// missing side counting as empty; anything else, arrays included, compares whole).
pub fn changed(a: &Value, b: &Value, at: &str, out: &mut BTreeSet<String>) {
    let empty = json!({});
    let (a, b) = match (a, b) {
        (Value::Null, Value::Object(_)) => (&empty, b),
        (Value::Object(_), Value::Null) => (a, &empty),
        _ => (a, b),
    };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                let path = if at.is_empty() {
                    k.clone()
                } else {
                    format!("{at}.{k}")
                };
                let null = Value::Null;
                changed(
                    x.get(k).unwrap_or(&null),
                    y.get(k).unwrap_or(&null),
                    &path,
                    out,
                );
            }
        }
        _ if a != b && !at.is_empty() => {
            out.insert(at.to_string());
        }
        _ => {}
    }
}
