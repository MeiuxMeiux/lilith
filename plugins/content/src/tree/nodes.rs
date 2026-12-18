//! Create, read, rename. New nodes start as drafts at the end of their siblings.

use lilith_store::{params, Conn, Ulid};

use super::types::COLS;
use super::{slug_err, slug_key, Error, Kind, Node, Result, Tree};

/// One node inside a transaction, or [`Error::NotFound`].
pub(super) fn get_in(c: &Conn<'_>, id: &str) -> Result<Node> {
    let sql = format!("SELECT {COLS} FROM content_nodes WHERE id = ?1");
    c.opt(&sql, params![id])?
        .ok_or_else(|| Error::NotFound(id.into()))
}

/// The next free position under `parent` ('' = root).
pub(super) fn next_position(c: &Conn<'_>, parent: &str) -> Result<i64> {
    let (n,): (i64,) = c.one(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM content_nodes WHERE parent_id = ?1",
        params![parent],
    )?;
    Ok(n)
}

impl Tree {
    /// Add a draft node under `parent` (`None` = root), last among its siblings.
    pub fn create(
        &self,
        parent: Option<&str>,
        kind: Kind,
        slug: &str,
        title: &str,
    ) -> Result<Node> {
        let key = slug_key(slug)?;
        let (id, now) = (Ulid::new().to_string(), self.now());
        let p = parent.unwrap_or("");
        self.write(|c| {
            if let Some(p) = parent {
                get_in(c, p)?;
            }
            let pos = next_position(c, p)?;
            c.execute(
                "INSERT INTO content_nodes (id, parent_id, kind, slug, slug_key, title,
                 position, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![id, p, kind.as_str(), slug, key, title, pos, now],
            )?;
            get_in(c, &id)
        })
        .map_err(|e| slug_err(e, slug))
    }

    /// One node.
    pub fn get(&self, id: &str) -> Result<Node> {
        self.read(|c| get_in(c, id))
    }

    /// Children of `parent` (`None` = root) in order, archived included.
    pub fn children(&self, parent: Option<&str>) -> Result<Vec<Node>> {
        let sql =
            format!("SELECT {COLS} FROM content_nodes WHERE parent_id = ?1 ORDER BY position, id");
        self.read(|c| Ok(c.all(&sql, params![parent.unwrap_or("")])?))
    }

    /// Find a child by slug, case-insensitively.
    pub fn child_by_slug(&self, parent: Option<&str>, slug: &str) -> Result<Option<Node>> {
        let sql =
            format!("SELECT {COLS} FROM content_nodes WHERE parent_id = ?1 AND slug_key = ?2");
        let key = slug.to_lowercase();
        self.read(|c| Ok(c.opt(&sql, params![parent.unwrap_or(""), key])?))
    }

    /// Change a node's slug (still unique under its parent, case-folded).
    pub fn rename(&self, id: &str, slug: &str) -> Result<Node> {
        let key = slug_key(slug)?;
        let now = self.now();
        self.write(|c| {
            get_in(c, id)?;
            c.execute(
                "UPDATE content_nodes SET slug = ?1, slug_key = ?2, updated_at = ?3 WHERE id = ?4",
                params![slug, key, now, id],
            )?;
            get_in(c, id)
        })
        .map_err(|e| slug_err(e, slug))
    }

    /// Change a node's title.
    pub fn retitle(&self, id: &str, title: &str) -> Result<Node> {
        let now = self.now();
        self.write(|c| {
            get_in(c, id)?;
            c.execute(
                "UPDATE content_nodes SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![title, now, id],
            )?;
            get_in(c, id)
        })
    }
}
