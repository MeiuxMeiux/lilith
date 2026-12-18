//! Move and reorder. A move never creates a cycle ([`Error::Cycle`]) and keeps slugs
//! unique under the new parent ([`Error::SlugTaken`]); siblings stay densely numbered.

use lilith_store::{params, Conn};

use super::nodes::get_in;
use super::{slug_err, Error, Node, Result, Tree};

/// Deepest ancestor walk before giving up (a corrupt loop must not spin forever).
const MAX_DEPTH: usize = 10_000;

/// True if `id` is `node` or one of its ancestors.
fn is_self_or_ancestor(c: &Conn<'_>, id: &str, node: &str) -> Result<bool> {
    let mut cur = node.to_string();
    for _ in 0..MAX_DEPTH {
        if cur == id {
            return Ok(true);
        }
        let (parent,): (String,) = c
            .opt(
                "SELECT parent_id FROM content_nodes WHERE id = ?1",
                params![cur],
            )?
            .ok_or_else(|| Error::NotFound(cur.clone()))?;
        if parent.is_empty() {
            return Ok(false);
        }
        cur = parent;
    }
    Err(Error::Cycle {
        node: id.into(),
        parent: node.into(),
    })
}

/// Put `id` at `index` (clamped; `None` = last) among the children of `parent`.
fn place(c: &Conn<'_>, parent: &str, id: &str, index: Option<usize>) -> Result<()> {
    let mut ids: Vec<String> = c
        .all::<(String,)>(
            "SELECT id FROM content_nodes WHERE parent_id = ?1 AND id <> ?2
             ORDER BY position, id",
            params![parent, id],
        )?
        .into_iter()
        .map(|(s,)| s)
        .collect();
    let at = index.unwrap_or(ids.len()).min(ids.len());
    ids.insert(at, id.to_string());
    for (pos, sib) in ids.iter().enumerate() {
        let pos = i64::try_from(pos).unwrap_or(i64::MAX);
        c.execute(
            "UPDATE content_nodes SET position = ?1 WHERE id = ?2 AND position <> ?1",
            params![pos, sib],
        )?;
    }
    Ok(())
}

impl Tree {
    /// Move `id` under `parent` (`None` = root) at `index` (`None` = last).
    pub fn move_to(&self, id: &str, parent: Option<&str>, index: Option<usize>) -> Result<Node> {
        let now = self.now();
        let mut slug = String::new();
        self.write(|c| {
            let node = get_in(c, id)?;
            slug = node.slug.clone();
            let p = parent.unwrap_or("");
            if let Some(p) = parent {
                get_in(c, p)?;
                if is_self_or_ancestor(c, id, p)? {
                    return Err(Error::Cycle {
                        node: id.into(),
                        parent: p.into(),
                    });
                }
            }
            let old = node.parent.unwrap_or_default();
            c.execute(
                "UPDATE content_nodes SET parent_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![p, now, id],
            )?;
            place(c, p, id, index)?;
            if old != p {
                close_gap(c, &old)?;
            }
            get_in(c, id)
        })
        .map_err(|e| slug_err(e, &slug))
    }

    /// Reorder `id` among its current siblings.
    pub fn reorder(&self, id: &str, index: usize) -> Result<Node> {
        let parent = self.get(id)?.parent;
        self.move_to(id, parent.as_deref(), Some(index))
    }
}

/// Renumber the remaining children of `parent` 0..n after one left.
fn close_gap(c: &Conn<'_>, parent: &str) -> Result<()> {
    let first: Option<(String,)> = c.opt(
        "SELECT id FROM content_nodes WHERE parent_id = ?1 ORDER BY position, id LIMIT 1",
        params![parent],
    )?;
    match first {
        Some((id,)) => place(c, parent, &id, Some(0)),
        None => Ok(()),
    }
}
