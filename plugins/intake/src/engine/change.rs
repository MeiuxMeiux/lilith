//! Corrections (BK-06), the pure half: what changed between two versions of a booking,
//! as lines a person reads in the change notice, and whether undo is still open.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One version of a booking as the customer sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub start_ms: i64,
    pub end_ms: i64,
    pub tz: String,
    pub details: Value,
}

/// One changed field: `from` and `to` as text (times as UTC ms; the notice formats them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub field: String,
    pub from: String,
    pub to: String,
}

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// Every field that differs, times first, then details keys in order.
pub fn diff(a: &Snapshot, b: &Snapshot) -> Vec<Line> {
    let mut out = Vec::new();
    let mut put = |f: &str, x: String, y: String| {
        if x != y {
            out.push(Line {
                field: f.into(),
                from: x,
                to: y,
            });
        }
    };
    put("start", a.start_ms.to_string(), b.start_ms.to_string());
    put("end", a.end_ms.to_string(), b.end_ms.to_string());
    put("tz", a.tz.clone(), b.tz.clone());
    let empty = serde_json::Map::new();
    let (da, db) = (
        a.details.as_object().unwrap_or(&empty),
        b.details.as_object().unwrap_or(&empty),
    );
    let mut keys: Vec<&String> = da.keys().chain(db.keys()).collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        put(k, text(da.get(k)), text(db.get(k)));
    }
    out
}

/// Reschedule when a time moved, else an edit of details.
pub fn kind(lines: &[Line]) -> &'static str {
    if lines.iter().any(|l| l.field == "start" || l.field == "end") {
        "reschedule"
    } else {
        "edit"
    }
}

/// Undo is open strictly before `until`.
pub fn undo_open(now: i64, until: i64) -> bool {
    now < until
}
