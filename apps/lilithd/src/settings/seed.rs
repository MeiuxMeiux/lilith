//! Seed a plugin's settings from a product's files (a product server's `seed` verb). The
//! parts (one JSON object per file) merge into one object, checked against the plugin's
//! schema exactly like a panel save ([`super::check`]). A NEW revision (append-only,
//! audited as `plugin.settings` by [`SEED_BY`]) is written only when the plugin has no
//! saved settings yet, or with `update` when the latest revision was itself a seed: a
//! panel edit is never overwritten (it is reported as held).

use serde_json::{Map, Value};

use super::{audit, check, schema_of};
use crate::state::AppState;

/// `saved_by` of a seeded revision.
pub const SEED_BY: &str = "seed";

/// What a seed did to one plugin's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seeded {
    /// A new revision with this number.
    Saved(i64),
    /// The latest revision already equals the files.
    Same,
    /// The files differ, but the latest revision is a panel edit (or `update` was off).
    Held { by: String },
}

/// Merge `parts` into one object: nested objects merge, arrays concatenate (no repeats),
/// a key set twice to two different values is an error naming it.
pub fn merge(parts: &[Value]) -> Result<Value, String> {
    let mut out = Map::new();
    for p in parts {
        let obj = p.as_object().ok_or("a settings file is not a table")?;
        into(&mut out, obj, "")?;
    }
    Ok(Value::Object(out))
}

fn into(out: &mut Map<String, Value>, add: &Map<String, Value>, at: &str) -> Result<(), String> {
    for (k, v) in add {
        let key = if at.is_empty() {
            k.clone()
        } else {
            format!("{at}.{k}")
        };
        match (out.get_mut(k), v) {
            (None, _) => {
                out.insert(k.clone(), v.clone());
            }
            (Some(Value::Object(o)), Value::Object(a)) => into(o, a, &key)?,
            (Some(Value::Array(o)), Value::Array(a)) => {
                for x in a {
                    if !o.contains(x) {
                        o.push(x.clone());
                    }
                }
            }
            (Some(old), _) if old == v => {}
            (Some(_), _) => return Err(format!("settings key {key} is set twice")),
        }
    }
    Ok(())
}

/// Check `input` against plugin `id`'s schema and save it per the module rules.
pub fn seed(st: &AppState, id: &str, input: &Value, update: bool) -> Result<Seeded, String> {
    let schema = schema_of(st, id).ok_or_else(|| format!("{id}: no settings schema"))?;
    let clean = check::check(&schema, input, 0, "")
        .map_err(|(code, key)| format!("{id} settings: {code} at {key}"))?;
    let q = "SELECT json, saved_by FROM plugin_settings_revs WHERE plugin = ?1
             ORDER BY rev DESC LIMIT 1";
    let done = st.store.write(|c| {
        let latest: Option<(String, String)> = c.opt(q, [id])?;
        let Some((json, by)) = latest else {
            return audit::save(c, id, &clean, SEED_BY).map(Seeded::Saved);
        };
        if serde_json::from_str::<Value>(&json).ok().as_ref() == Some(&clean) {
            return Ok(Seeded::Same);
        }
        match update && by == SEED_BY {
            true => audit::save(c, id, &clean, SEED_BY).map(Seeded::Saved),
            false => Ok(Seeded::Held { by }),
        }
    });
    done.map_err(|e| format!("{id} settings: {e}"))
}

/// One summary line for a seed report.
pub fn line(id: &str, s: &Seeded) -> String {
    match s {
        Seeded::Saved(rev) => format!("settings {id}: saved revision {rev}"),
        Seeded::Same => format!("settings {id}: unchanged"),
        Seeded::Held { by } if by == SEED_BY => {
            format!("settings {id}: changed; `seed --update` adds a revision")
        }
        Seeded::Held { by } => {
            format!("settings {id}: edited in the panel (by {by}); not overwritten")
        }
    }
}
