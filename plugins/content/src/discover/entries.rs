//! Visible nodes and their text: the one place that decides what discover may show.

use lilith_store::{params, Conn, FromRow, Row};
use serde_json::Value;

use super::{text, Result};

/// One visible node: `chain` is root-to-node ids, `path` the slug path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub chain: String,
    pub path: String,
    pub kind: String,
    pub title: String,
    pub published: i64,
    pub updated: i64,
}

impl FromRow for Entry {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            chain: r.get(1)?,
            path: r.get(2)?,
            kind: r.get(3)?,
            title: r.get(4)?,
            published: r.get(5)?,
            updated: r.get(6)?,
        })
    }
}

const VISIBLE: &str = "WITH RECURSIVE vis(id, chain, path) AS (
    SELECT id, id, slug FROM content_nodes WHERE parent_id = '' AND status = 'published'
    UNION ALL
    SELECT n.id, vis.chain || '/' || n.id, vis.path || '/' || n.slug
    FROM content_nodes n JOIN vis ON n.parent_id = vis.id WHERE n.status = 'published')
  SELECT n.id, vis.chain, vis.path, n.kind, n.title,
    COALESCE(n.published_at, n.updated_at), n.updated_at
  FROM vis JOIN content_nodes n ON n.id = vis.id ORDER BY vis.path";

/// Every visible node, ordered by slug path.
pub fn visible(c: &Conn<'_>) -> Result<Vec<Entry>> {
    Ok(c.all(VISIBLE, [])?)
}

/// The site's main nav: published root pages except `home`, as (slug, title), in tree
/// order (`position`, then title). Imports set `position` from the fixture's nav order.
pub fn menu(c: &Conn<'_>) -> Result<Vec<(String, String)>> {
    Ok(c.all(
        "SELECT slug, title FROM content_nodes
         WHERE parent_id = '' AND status = 'published' AND kind = 'page' AND slug <> 'home'
         ORDER BY position, title",
        [],
    )?)
}

/// `(summary, lowered text)` of a node: its own `summary` setting if set, else derived
/// from the latest revision's blocks.
pub fn doc(c: &Conn<'_>, id: &str) -> Result<(String, String)> {
    let blocks = body(c, id)?.map(|(_, b)| b).unwrap_or_default();
    let text = text::lower(&blocks);
    let own: Option<(String,)> = c.opt(
        "SELECT value FROM content_settings
         WHERE node_id = ?1 AND key = 'summary' AND value IS NOT NULL",
        params![id],
    )?;
    let summary = own.map(|(s,)| s).unwrap_or_else(|| text::summary(&text));
    Ok((summary, text))
}

/// `(rev, blocks)` of a node's latest revision (what discover and the site show), or
/// `None` before its first revision. Unparseable bodies read as no blocks.
pub fn body(c: &Conn<'_>, id: &str) -> Result<Option<(i64, Vec<Value>)>> {
    let row: Option<(i64, String)> = c.opt(
        "SELECT rev, body FROM content_revisions WHERE node_id = ?1 ORDER BY rev DESC LIMIT 1",
        params![id],
    )?;
    Ok(row.map(|(rev, b)| (rev, serde_json::from_str(&b).unwrap_or_default())))
}
