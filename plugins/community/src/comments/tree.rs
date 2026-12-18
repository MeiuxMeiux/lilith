//! The public comment tree for a node in ONE statement (W4-04): every public comment
//! (visible, not shadowed or hidden; deleted ones stay as tombstones) at depth <= 4,
//! walked in `path` order over the (node_id, path) index, each row with its cached
//! up/down counters. Ranking happens here, not in SQL (the bundled SQLite has no math
//! functions for wilson/hot/controversial): the top [`ROOTS`] roots by the sort, each
//! with its subtree (children ranked the same way), cut at [`MAX_NODES`] in pre-order.
//! The caller checks the comments switch first ([`Comments::comments_on`]).

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use lilith_store::params;
use serde::Serialize;

use super::body::{Body, TOMBSTONE};
use super::{Comments, Result};
use crate::votes::Rank;

/// Roots returned at most.
pub const ROOTS: usize = 25;
/// Levels returned (roots are depth 1).
pub const MAX_DEPTH: i64 = 4;
/// Nodes returned at most.
pub const MAX_NODES: usize = 150;

/// One comment in the tree, pre-order (a root, then its subtree).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeNode {
    pub id: String,
    pub parent: Option<String>,
    pub depth: i64,
    pub author: String,
    /// Skin-rendered body (the tombstone for a deleted comment).
    pub html: String,
    pub deleted: bool,
    pub up: i64,
    pub down: i64,
    pub created_at: i64,
}

/// id, parent, depth, author, body, created, deleted (SQLite 0/1, not a JSON bool), up, down.
type Row = (
    String,
    Option<String>,
    i64,
    String,
    String,
    i64,
    i64,
    i64,
    i64,
);

const SQL: &str = "
    SELECT json_array(k.id, k.parent_id, k.depth, k.author_id, k.body, k.created_at,
           k.deleted_at IS NOT NULL, COALESCE(u.n, 0), COALESCE(d.n, 0))
      FROM community_comments k
      LEFT JOIN community_counters u ON u.target_kind = 'comment' AND u.target_id = k.id
           AND u.key = 'up'
      LEFT JOIN community_counters d ON d.target_kind = 'comment' AND d.target_id = k.id
           AND d.key = 'down'
     WHERE k.node_id = ?1 AND k.depth <= ?2 AND k.status = 'visible' AND k.shadow = 0
       AND k.hidden_at IS NULL
     ORDER BY k.path";

impl Comments {
    /// The ranked public tree on `node` (see the module docs). One statement.
    pub fn tree(&self, node: &str, sort: Rank) -> Result<Vec<TreeNode>> {
        // Every statement this read runs is counted where it is issued.
        let rows: Vec<(String,)> = self.read(|c| {
            self.stmts.fetch_add(1, Ordering::Relaxed);
            Ok(c.all(SQL, params![node, MAX_DEPTH])?)
        })?;
        let now = self.now();
        let mut kids: HashMap<Option<String>, Vec<TreeNode>> = HashMap::new();
        for (j,) in &rows {
            let Ok((id, parent, depth, author, body, at, deleted, up, down)) =
                serde_json::from_str::<Row>(j)
            else {
                continue;
            };
            let deleted = deleted != 0;
            let html = match deleted {
                true => Body::from_json(&serde_json::json!([{ "text": TOMBSTONE }]).to_string()),
                false => Body::from_json(&body),
            }
            .html();
            let n = TreeNode {
                id,
                parent,
                depth,
                author,
                html,
                deleted,
                up,
                down,
                created_at: at,
            };
            kids.entry(n.parent.clone()).or_default().push(n);
        }
        for v in kids.values_mut() {
            v.sort_by(|a, b| {
                let k = |n: &TreeNode| sort.key(n.up, n.down, n.created_at, now);
                k(b).total_cmp(&k(a))
                    .then(b.created_at.cmp(&a.created_at))
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
        let mut out = Vec::new();
        let roots = kids.remove(&None).unwrap_or_default();
        for r in roots.into_iter().take(ROOTS) {
            walk(r, &mut kids, &mut out);
        }
        Ok(out)
    }

    /// Is comment `id` on `node`? (Unknown or malformed ids are not.)
    pub fn on_node(&self, id: &str, node: &str) -> bool {
        let q = "SELECT 1 FROM community_comments WHERE id = ?1 AND node_id = ?2";
        self.read(|c| Ok(c.opt::<(i64,)>(q, params![id, node])?))
            .is_ok_and(|r| r.is_some())
    }

    /// Statements [`Comments::tree`] has issued on this handle (for the one-query test).
    #[doc(hidden)]
    pub fn tree_statements(&self) -> u64 {
        self.stmts.load(Ordering::Relaxed)
    }
}

fn walk(n: TreeNode, kids: &mut HashMap<Option<String>, Vec<TreeNode>>, out: &mut Vec<TreeNode>) {
    if out.len() >= MAX_NODES {
        return;
    }
    let below = kids.remove(&Some(n.id.clone())).unwrap_or_default();
    out.push(n);
    for k in below {
        walk(k, kids, out);
    }
}
