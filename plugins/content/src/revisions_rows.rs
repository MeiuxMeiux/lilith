//! Revision rows: decoding, body validation and the single-row read.

use lilith_store::{params, Conn, FromRow, Row as SqlRow};
use serde_json::Value;

use crate::revisions::{RevError, Revision, MAX_BLOCKS, MAX_BODY};

type Result<T> = std::result::Result<T, RevError>;

/// Raw row; the body is parsed by [`from_row`].
pub(crate) struct Row(String, i64, String, String, Option<i64>, i64);

impl FromRow for Row {
    fn from_row(r: &SqlRow<'_>) -> rusqlite::Result<Self> {
        Ok(Row(
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
        ))
    }
}

pub(crate) const COLS: &str = "node_id, rev, body, author, restored_from, created_at";

pub(crate) fn from_row(r: Row) -> Result<Revision> {
    let blocks = serde_json::from_str(&r.2).map_err(|e| RevError::BadBody(e.to_string()))?;
    Ok(Revision {
        node_id: r.0,
        rev: r.1,
        blocks,
        author: r.3,
        restored_from: r.4,
        created_at: r.5,
    })
}

/// Every block must be an object with a string `kind`; unknown kinds are kept (they
/// render as the placeholder). Returns the canonical JSON body.
pub(crate) fn body_of(blocks: &[Value]) -> Result<String> {
    if blocks.len() > MAX_BLOCKS {
        return Err(RevError::BadBody(format!("more than {MAX_BLOCKS} blocks")));
    }
    if let Some(i) = blocks.iter().position(|b| !b["kind"].is_string()) {
        return Err(RevError::BadBody(format!("block {i} has no string kind")));
    }
    let s = serde_json::to_string(blocks).map_err(|e| RevError::BadBody(e.to_string()))?;
    if s.len() > MAX_BODY {
        return Err(RevError::BadBody(format!("body over {MAX_BODY} bytes")));
    }
    Ok(s)
}

pub(crate) fn get_in(c: &Conn<'_>, node: &str, rev: i64) -> Result<Revision> {
    let sql = format!("SELECT {COLS} FROM content_revisions WHERE node_id = ?1 AND rev = ?2");
    let row: Option<Row> = c.opt(&sql, params![node, rev])?;
    from_row(row.ok_or_else(|| RevError::NotFound {
        node: node.into(),
        rev,
    })?)
}
