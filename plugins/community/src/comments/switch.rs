//! Per-node comments on/off with nearest-ancestor inheritance (the content settings
//! rule): a node's own value wins, else the nearest ancestor's; an explicit child
//! value overrides its parent either way. Clearing stores NULL (= inherit); nothing
//! is deleted. Nothing set anywhere on the lineage = off (opt-in).

use lilith_store::{params, Conn};

use super::{Comments, Result};

const KEY: &str = "comments";

/// The effective switch for a lineage (node first, then ancestors).
pub(super) fn on_in(c: &Conn<'_>, lineage: &[String]) -> Result<bool> {
    for n in lineage {
        let v: Option<(Option<String>,)> = c.opt(
            "SELECT value FROM community_node_settings WHERE node_id = ?1 AND key = ?2",
            params![n, KEY],
        )?;
        if let Some((Some(v),)) = v {
            return Ok(v == "on");
        }
    }
    Ok(false)
}

impl Comments {
    /// Whether comments are on at `node` (own value, else nearest ancestor's).
    pub fn comments_on(&self, node: &str) -> Result<bool> {
        let lineage = self.lineage(node)?;
        self.read(|c| on_in(c, &lineage))
    }

    /// Turn comments on or off at `node` for its subtree (admin; host checks the
    /// permission). Comments already posted are kept either way.
    pub fn set_comments(&self, node: &str, on: bool) -> Result<()> {
        self.put_switch(node, Some(if on { "on" } else { "off" }))
    }

    /// Drop `node`'s own value: it inherits from the nearest ancestor again.
    pub fn inherit_comments(&self, node: &str) -> Result<()> {
        self.put_switch(node, None)
    }

    fn put_switch(&self, node: &str, v: Option<&str>) -> Result<()> {
        self.lineage(node)?;
        let now = self.now();
        self.write(|c| {
            c.execute(
                "INSERT INTO community_node_settings (node_id, key, value, updated_at)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (node_id, key)
                 DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![node, KEY, v, now],
            )?;
            Ok(())
        })
    }
}
