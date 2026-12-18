//! The activity log's row reader (split from admin_audit.rs at its line cap): who acted,
//! plain words, and only the allowlisted detail fields of a row's `data`.

use lilith_store::Ulid;
use serde_json::{Map, Value};

/// Detail fields that may be shown; everything else in `data` stays on the server.
const KEEP: &[&str] = &[
    "role", "from", "to", "perm", "version", "plugin", "key", "enabled", "slug", "kind",
];
/// Plain words for known actions; others read as their action with separators spaced.
#[rustfmt::skip]
const WORDS: &[(&str, &str)] = &[
    ("rbac.RoleChanged", "changed someone's role"), ("rbac.UserCreated", "added a person"),
    ("rbac.UserRemoved", "removed a person"), ("rbac.RoleCreated", "made a new role"),
    ("rbac.PermGranted", "gave a role a permission"), ("rbac.PermRevoked", "took a permission from a role"),
    ("waivers.publish", "published a waiver"), ("waivers.doc", "edited a waiver"),
    ("waivers.revoke", "revoked a signed waiver"), ("waivers.setting", "changed a waiver setting"),
    ("plugin.settings", "changed plugin settings"), ("settings.passphrase", "changed the passphrase rule"),
];
/// `key: value` pairs of an event's `Debug` text (rbac/setup/device hooks store that):
/// strings unquoted, `Some(x)` unwrapped, `Ulid(n)` turned back into its text id.
fn debug_pairs(s: &str) -> Map<String, Value> {
    let mut out = Map::new();
    let body = s
        .split_once('{')
        .map_or("", |(_, b)| b.trim_end_matches('}'));
    for part in body.split(", ") {
        let Some((k, v)) = part.split_once(": ") else {
            continue;
        };
        let mut v = v
            .trim()
            .trim_start_matches("Some(")
            .trim_end_matches(')')
            .to_string();
        if let Some(n) = v.strip_prefix("Ulid(").and_then(|n| n.parse::<u128>().ok()) {
            v = Ulid::from_parts((n >> 80) as u64, n).to_string();
        }
        out.insert(k.trim().into(), Value::String(v.trim_matches('"').into()));
    }
    out
}

/// Who acted (hooks name themselves; the user is in the event) and the shown details.
pub(super) fn read_row(actor: &str, data: &str) -> (String, Map<String, Value>) {
    let mut d: Map<String, Value> = serde_json::from_str(data).unwrap_or_default();
    if let Some(Value::String(ev)) = d.get("event").cloned() {
        d = debug_pairs(&ev);
    }
    let who = match d.get("actor").and_then(Value::as_str) {
        Some(a) if a.parse::<Ulid>().is_ok() => a.to_string(),
        _ => actor.to_string(),
    };
    let short = |v: &Value| match v {
        Value::String(s) => s.len() <= 64,
        v => v.is_number() || v.is_boolean(),
    };
    d.retain(|k, v| KEEP.contains(&k.as_str()) && short(v));
    (who, d)
}

pub(super) fn words(action: &str) -> String {
    WORDS
        .iter()
        .find(|w| w.0 == action)
        .map_or_else(|| action.replace(['.', '_'], " "), |w| w.1.to_string())
}

pub(super) fn id_like(t: &str) -> bool {
    t.len() <= 64
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-/".contains(c))
}
