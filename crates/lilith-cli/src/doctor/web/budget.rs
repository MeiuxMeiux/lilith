//! Page weight: bytes (HTML + declared image bytes) and <img> count against a `--budget`
//! JSON file `{"page_bytes": N, "images": N}`, and against a ratchet file
//! `{"<url>": {"page_bytes": N, "images": N}}` where any growth fails. The ratchet is
//! written only with `--ratchet-write`: a new file is create_new; an existing one is
//! replaced via a temp file + rename with its old bytes kept as the first free `.bak`.

use super::disk::store;
use crate::doctor::Check;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct Stats {
    pub page_bytes: u64,
    pub images: u64,
}

impl Stats {
    fn get(&self, k: &str) -> u64 {
        if k == "images" {
            self.images
        } else {
            self.page_bytes
        }
    }
}

const KEYS: [&str; 2] = ["page_bytes", "images"];

fn read_json(p: &Path) -> Result<Value, String> {
    let t = fs::read_to_string(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{} is not JSON: {e}", p.display()))
}

/// Keys whose current value is above `limit`'s, as "key now > max".
fn over(s: Stats, limit: &Value) -> Vec<String> {
    KEYS.iter()
        .filter_map(|k| {
            let max = limit.get(*k)?.as_u64()?;
            (s.get(k) > max).then(|| format!("{k} {} > {max}", s.get(k)))
        })
        .collect()
}

pub fn budgets(s: Stats, file: Option<&Path>) -> Check {
    let id = "budgets";
    let now = format!("page_bytes {} images {}", s.page_bytes, s.images);
    let Some(p) = file else {
        return Check::pass(id, format!("{now} (no --budget file)"));
    };
    match read_json(p) {
        Err(e) => Check::fail(
            id,
            e,
            "pass a JSON file like {\"page_bytes\": 500000, \"images\": 30}",
        ),
        Ok(b) => match over(s, &b) {
            o if o.is_empty() => Check::pass(id, format!("{now} within {}", p.display())),
            o => Check::fail(
                id,
                format!("over budget: {}", o.join(", ")),
                "trim the page or raise the budget file on purpose",
            ),
        },
    }
}

pub fn ratchet(s: Stats, url: &str, file: Option<&Path>, write: bool) -> Check {
    let id = "ratchet";
    let Some(p) = file else {
        return Check::pass(id, "skipped: no --ratchet file given");
    };
    let mut map = match p.exists().then(|| read_json(p)) {
        None => Map::new(),
        Some(Ok(Value::Object(m))) => m,
        Some(Ok(_)) => {
            return Check::fail(
                id,
                format!("{} is not a JSON object", p.display()),
                "fix or move the ratchet file",
            )
        }
        Some(Err(e)) => return Check::fail(id, e, "fix or move the ratchet file"),
    };
    let stored = map.get(url).cloned();
    let grew = stored.as_ref().map(|v| over(s, v)).unwrap_or_default();
    if write {
        map.insert(
            url.into(),
            json!({"page_bytes": s.page_bytes, "images": s.images}),
        );
        let text = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default() + "\n";
        return match store(p, &text) {
            Ok(None) => Check::pass(id, format!("ratchet recorded in new {}", p.display())),
            Ok(Some(bak)) => Check::pass(
                id,
                format!(
                    "ratchet updated in {} (old kept at {})",
                    p.display(),
                    bak.display()
                ),
            ),
            Err(e) => Check::fail(
                id,
                format!("cannot write {}: {e}", p.display()),
                "check the ratchet path is writable",
            ),
        };
    }
    match (stored, grew.is_empty()) {
        (None, _) => Check::warn(
            id,
            format!("no ratchet stored for {url}"),
            "run again with --ratchet-write to record it",
        ),
        (Some(_), true) => Check::pass(id, "no growth vs the stored ratchet"),
        (Some(_), false) => Check::fail(
            id,
            format!("regressed: {}", grew.join(", ")),
            "shrink the page, or accept it with --ratchet-write",
        ),
    }
}
