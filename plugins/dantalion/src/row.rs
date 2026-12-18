//! The stored item row and its one-statement JSON read (every column in one value).

use serde::Serialize;

/// One stored item. `author_hash` only; the name was never kept.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemRow {
    pub id: String,
    pub kind: String,
    pub community: String,
    pub thread_id: Option<String>,
    pub author_hash: Option<String>,
    pub title: String,
    pub body: String,
    pub score: i64,
    pub created_at: i64,
    pub source: String,
}

pub(crate) const ROW: &str =
    "SELECT json_array(id, kind, community, thread_id, author_hash, title, body,
    score, created_at, source) FROM dantalion_items";

type Tuple = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    i64,
    i64,
    String,
);

pub(crate) fn row(j: &str) -> Option<ItemRow> {
    let t: Tuple = serde_json::from_str(j).ok()?;
    let (id, kind, community, thread_id, author_hash, title, body, score, created_at, source) = t;
    Some(ItemRow {
        id,
        kind,
        community,
        thread_id,
        author_hash,
        title,
        body,
        score,
        created_at,
        source,
    })
}

pub(crate) fn rows(v: Vec<(String,)>) -> Vec<ItemRow> {
    v.iter().filter_map(|(j,)| row(j)).collect()
}
