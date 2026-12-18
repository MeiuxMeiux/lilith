//! The ingest schema (W7-03): `{"items": [...]}`, at most [`MAX_ITEMS`] items and
//! [`MAX_BYTES`] of JSON. Each item is checked on its own (closed key set, types, sizes,
//! names); one bad item is refused with its index and reason, the rest still stage.

use serde_json::{Map, Value};

use crate::item::{author_hash, valid_community, Kind, RawItem};

pub const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_ITEMS: usize = 500;
const KEYS: [&str; 10] = [
    "id",
    "kind",
    "community",
    "thread",
    "parent",
    "author",
    "title",
    "body",
    "score",
    "created",
];

/// One checked item and the hash of its author (the name is dropped here).
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub item: RawItem,
    pub author_hash: Option<String>,
}

fn id_ok(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn opt_str(o: &Map<String, Value>, k: &str, max: usize) -> Result<Option<String>, String> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.chars().count() <= max => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(format!("{k}: longer than {max}")),
        Some(_) => Err(format!("{k}: string expected")),
    }
}

/// Check one item object.
pub fn check(v: &Value) -> Result<Checked, String> {
    let o = v.as_object().ok_or("item: object expected")?;
    if let Some(k) = o.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!("{k}: unknown key"));
    }
    let id = opt_str(o, "id", 64)?
        .filter(|s| id_ok(s))
        .ok_or("id: [A-Za-z0-9_-]{1,64}")?;
    let kind = opt_str(o, "kind", 10)?
        .and_then(|k| Kind::parse(&k))
        .ok_or("kind: post|comment")?;
    let community = opt_str(o, "community", 32)?
        .filter(|c| valid_community(c))
        .ok_or("community: [A-Za-z0-9_]{2,32}")?;
    let created = o
        .get("created")
        .and_then(Value::as_i64)
        .filter(|t| *t > 0)
        .ok_or("created: unix seconds")?;
    let score = match o.get("score") {
        None | Some(Value::Null) => 0,
        Some(s) => s.as_i64().ok_or("score: integer expected")?,
    };
    let author = opt_str(o, "author", 64)?;
    let item = RawItem {
        id,
        kind,
        community,
        thread: opt_str(o, "thread", 64)?,
        parent: opt_str(o, "parent", 64)?,
        author: None,
        title: opt_str(o, "title", 300)?.unwrap_or_default(),
        body: opt_str(o, "body", 40_000)?.unwrap_or_default(),
        score,
        created,
    };
    let author_hash = author_hash(author.as_deref());
    Ok(Checked { item, author_hash })
}

/// Parse a request body: every item checked, or the whole body refused.
pub fn parse(body: &str) -> Result<Vec<Result<Checked, String>>, String> {
    if body.len() > MAX_BYTES {
        return Err(format!("body: larger than {MAX_BYTES} bytes"));
    }
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("body: bad json at line {}", e.line()))?;
    let items = match v.get("items") {
        Some(Value::Array(a)) if v.as_object().is_some_and(|o| o.len() == 1) => a,
        _ => return Err("body: {\"items\": [...]} expected".into()),
    };
    if items.len() > MAX_ITEMS {
        return Err(format!("items: more than {MAX_ITEMS}"));
    }
    Ok(items.iter().map(check).collect())
}
