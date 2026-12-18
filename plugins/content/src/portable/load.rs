//! Loading every node's portable document from the store in one snapshot.

use std::collections::BTreeMap;

use lilith_store::Conn;
use serde_json::Value;

use super::doc::{media, Doc};
use super::PortError;
use crate::tree::Node;

const NODE_COLS: &str =
    "id, parent_id, kind, slug, title, position, status, publish_at, published_at";

/// Every node's document, keyed by id, with its slug path (parents resolved in memory).
pub(super) fn load_all(c: &Conn<'_>) -> Result<BTreeMap<String, Doc>, PortError> {
    let nodes: Vec<Node> = c.all(&format!("SELECT {NODE_COLS} FROM content_nodes"), [])?;
    let by_id: BTreeMap<&str, &Node> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut settings: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let rows: Vec<(String, String, String)> = c.all(
        "SELECT node_id, key, value FROM content_settings WHERE value IS NOT NULL",
        [],
    )?;
    for (n, k, v) in rows {
        settings.entry(n).or_default().insert(k, v);
    }
    let bodies: Vec<(String, String)> = c.all(
        "SELECT r.node_id, r.body FROM content_revisions r WHERE r.rev =
         (SELECT MAX(rev) FROM content_revisions WHERE node_id = r.node_id)",
        [],
    )?;
    let mut body: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (n, b) in bodies {
        let v = serde_json::from_str(&b).map_err(|e| PortError::Corrupt(format!("{n}: {e}")))?;
        body.insert(n, v);
    }
    let mut out = BTreeMap::new();
    for n in &nodes {
        let Some(parent) = parent_path(&by_id, n) else {
            continue; // orphan or loop: not exportable
        };
        let b = body.remove(&n.id).unwrap_or_default();
        out.insert(
            n.id.clone(),
            Doc {
                id: n.id.clone(),
                kind: n.kind.as_str().into(),
                slug: n.slug.clone(),
                parent,
                title: n.title.clone(),
                status: n.status.as_str().into(),
                order: n.position,
                publish_at: n.publish_at,
                published_at: n.published_at,
                settings: settings.remove(&n.id).unwrap_or_default(),
                media: media(&b),
                body: b,
            },
        );
    }
    Ok(out)
}

/// The slug path of `n`'s parent, or `None` if the chain is broken or loops.
fn parent_path(by_id: &BTreeMap<&str, &Node>, n: &Node) -> Option<String> {
    let mut segs = Vec::new();
    let mut cur = n.parent.as_deref();
    while let Some(p) = cur {
        let node = by_id.get(p)?;
        segs.push(node.slug.as_str());
        if segs.len() > super::MAX_DIRS {
            return None;
        }
        cur = node.parent.as_deref();
    }
    segs.reverse();
    Some(segs.join("/"))
}
