//! One post or comment as an adapter hands it over, before it is stored. Adapters parse
//! loosely ([`RawItem::from_json`]): an item without an id or a time is skipped.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Post or comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Post,
    Comment,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Post, Kind::Comment];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Post => "post",
            Kind::Comment => "comment",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// An item from a source. `author` is the raw name; it is hashed on store, never kept.
/// `created` is unix seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct RawItem {
    pub id: String,
    pub kind: Kind,
    pub community: String,
    pub thread: Option<String>,
    pub parent: Option<String>,
    pub author: Option<String>,
    pub title: String,
    pub body: String,
    pub score: i64,
    pub created: i64,
}

fn text(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| match v.get(*k)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

fn int(v: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| match v.get(*k)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

impl RawItem {
    /// Parse one archive object. `kind` is the hint (`None`: a `kind` field, else a
    /// title means post); `community` fills a missing community field.
    pub fn from_json(v: &Value, kind: Option<Kind>, community: &str) -> Option<Self> {
        let kind = kind
            .or_else(|| text(v, &["kind"]).and_then(|k| Kind::parse(&k)))
            .unwrap_or(match v.get("title") {
                Some(Value::String(_)) => Kind::Post,
                _ => Kind::Comment,
            });
        Some(Self {
            id: text(v, &["id"])?,
            kind,
            community: text(v, &["community"]).unwrap_or_else(|| community.to_string()),
            thread: text(v, &["thread", "link_id"]),
            parent: text(v, &["parent", "parent_id"]),
            author: text(v, &["author"]),
            title: text(v, &["title"]).unwrap_or_default(),
            body: text(v, &["body", "text", "selftext"]).unwrap_or_default(),
            score: int(v, &["score"]).unwrap_or(0),
            created: int(v, &["created", "created_utc"])?,
        })
    }
}

/// SHA-256 hex of the lower-cased name; `None` for no author or a removed account.
pub fn author_hash(author: Option<&str>) -> Option<String> {
    let a = author?.trim().to_lowercase();
    if a.is_empty() || a == "[deleted]" || a == "[removed]" {
        return None;
    }
    let d = Sha256::digest(format!("dantalion-author:{a}").as_bytes());
    Some(d.iter().map(|b| format!("{b:02x}")).collect())
}

/// A removed or deleted body, which never overwrites a stored one.
pub fn is_tombstone(body: &str) -> bool {
    matches!(body.trim(), "[deleted]" | "[removed]")
}

/// Community names: 2..=32 of `[A-Za-z0-9_]` (spliced into source queries).
pub fn valid_community(s: &str) -> bool {
    (2..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
