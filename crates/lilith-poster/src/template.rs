//! `{{name}}` slots: every value is XML-escaped; an unknown slot fills as empty; a slot
//! name is `[a-z0-9_]{1,32}`, anything else is left as written text.

use std::collections::BTreeMap;

use lilith_echo::card::esc;
use sha2::{Digest, Sha256};

const MAX_NAME: usize = 32;

fn name_ok(n: &str) -> bool {
    (1..=MAX_NAME).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// `tpl` with each `{{name}}` replaced by the escaped `slots[name]` (empty when absent).
pub fn fill(tpl: &str, slots: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(tpl.len());
    let mut rest = tpl;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        match after.find("}}") {
            Some(end) if name_ok(&after[..end]) => {
                if let Some(v) = slots.get(&after[..end]) {
                    out.push_str(&esc(v));
                }
                rest = &after[end + 2..];
            }
            _ => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The content hash naming one poster: 32 hex chars of SHA-256 over the template, the
/// size and every slot, each length-prefixed (so no two inputs share a key).
pub fn key(tpl: &str, size: &str, slots: &BTreeMap<String, String>) -> String {
    let mut h = Sha256::new();
    let mut put = |s: &str| {
        h.update((s.len() as u64).to_be_bytes());
        h.update(s.as_bytes());
    };
    put("poster-v1");
    put(tpl);
    put(size);
    for (k, v) in slots {
        put(k);
        put(v);
    }
    h.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
