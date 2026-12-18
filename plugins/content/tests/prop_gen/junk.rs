//! Shape-free JSON helpers for the content prop suites: junk values (the "wrong type"),
//! columns nesting past the depth cap, and a recursive key walk.
use super::strs::{label, text};
use super::Rng;
use serde_json::{json, Value};

/// Any JSON value (bounded depth): the "wrong type" for any field.
pub fn junk(r: &mut Rng, depth: usize) -> Value {
    match r.below(if depth > 3 { 5 } else { 7 }) {
        0 => Value::Null,
        1 => json!(r.one_in(2)),
        2 => json!(r.next() as i64),
        3 => json!(-1.5e300),
        4 => json!(text(r)),
        5 => Value::Array((0..r.below(4)).map(|_| junk(r, depth + 1)).collect()),
        _ => {
            let m = (0..r.below(4)).map(|_| (label(r), junk(r, depth + 1)));
            Value::Object(m.collect())
        }
    }
}

/// `k` columns blocks nested around one heading.
pub fn nest(k: usize) -> Value {
    (0..k).fold(
        json!({"kind": "heading", "level": 2, "text": "deep"}),
        |b, _| json!({"kind": "columns", "columns": [[b]]}),
    )
}

/// Every object key in `v` (recursively), for the "no unknown field survives" check.
pub fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| {
            out.push(k.clone());
            keys(x, out)
        }),
        Value::Array(a) => a.iter().for_each(|x| keys(x, out)),
        _ => {}
    }
}
