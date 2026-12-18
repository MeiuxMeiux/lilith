//! Tags on nodes (`content_tags`) and tag pages rendered through lilith-skin blocks.
//! Untagging clears `active`; no row is deleted. Tag pages list visible nodes only.

use lilith_skin::render::{Block, Mark, Span};
use lilith_store::params;

use super::{visible, Discover, DiscoverError, Entry, Result};

/// Validate a tag and return its case-folded key.
pub fn tag_key(tag: &str) -> Result<String> {
    let n = tag.chars().count();
    let ok = (1..=48).contains(&n)
        && tag
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(tag.to_lowercase())
    } else {
        Err(DiscoverError::BadTag(tag.into()))
    }
}

impl Discover {
    /// Tag a node (re-tagging reactivates the row).
    pub fn tag(&self, node: &str, tag: &str) -> Result<()> {
        let key = tag_key(tag)?;
        let now = (self.clock)();
        self.write(|c| {
            let found: Option<(String,)> =
                c.opt("SELECT id FROM content_nodes WHERE id = ?1", params![node])?;
            if found.is_none() {
                return Err(DiscoverError::NoNode(node.into()));
            }
            c.execute(
                "INSERT INTO content_tags (node_id, tag_key, tag, active, updated_at)
                 VALUES (?1, ?2, ?3, 1, ?4) ON CONFLICT (node_id, tag_key)
                 DO UPDATE SET tag = excluded.tag, active = 1, updated_at = excluded.updated_at",
                params![node, key, tag, now],
            )?;
            Ok(())
        })
    }

    /// Remove a tag from a node (the row stays, inactive).
    pub fn untag(&self, node: &str, tag: &str) -> Result<()> {
        let key = tag_key(tag)?;
        let now = (self.clock)();
        self.write(|c| {
            c.execute(
                "UPDATE content_tags SET active = 0, updated_at = ?3
                 WHERE node_id = ?1 AND tag_key = ?2",
                params![node, key, now],
            )?;
            Ok(())
        })
    }

    /// Visible nodes carrying `tag`, newest first.
    pub fn tagged(&self, tag: &str) -> Result<Vec<Entry>> {
        let key = tag_key(tag)?;
        self.read(|c| {
            let ids: Vec<(String,)> = c.all(
                "SELECT node_id FROM content_tags WHERE tag_key = ?1 AND active = 1",
                params![key],
            )?;
            let mut out: Vec<Entry> = visible(c)?
                .into_iter()
                .filter(|e| ids.iter().any(|(id,)| id == &e.id))
                .collect();
            out.sort_by(|a, b| b.published.cmp(&a.published).then(a.id.cmp(&b.id)));
            Ok(out)
        })
    }

    /// The tag page as skin blocks: a heading and one linked line per node.
    pub fn tag_blocks(&self, tag: &str) -> Result<Vec<Block>> {
        let items = self.tagged(tag)?;
        let mut out = vec![Block::Heading {
            level: 1,
            text: format!("Tagged: {tag}"),
        }];
        if items.is_empty() {
            out.push(Block::Paragraph {
                text: "Nothing here yet.".into(),
            });
        }
        for e in items {
            let href = self.cfg().base.page(&e.path);
            let span = Span {
                text: e.title,
                marks: vec![Mark::Link { href }],
            };
            out.push(Block::RichText { spans: vec![span] });
        }
        Ok(out)
    }

    /// The tag page HTML (all markup from the skin renderer).
    pub fn tag_page(&self, tag: &str) -> Result<String> {
        Ok(self.tag_blocks(tag)?.iter().map(Block::html).collect())
    }
}
