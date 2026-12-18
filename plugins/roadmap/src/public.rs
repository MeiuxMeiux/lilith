//! Every public output: page, tag page (skin blocks -> HTML, escaped by the skin),
//! search; JSON Feed 1.1 and the JSON API live in [`crate::feed`]. Each one starts from
//! [`Board::public_items`]; nothing here reads the items table directly.

use lilith_skin::render::Block;

use crate::board::{Board, Item, Result};
use crate::card::{tag_key, Status};

/// Longest search query read (characters) and most hits returned.
pub const MAX_QUERY: usize = 100;
pub const SEARCH_CAP: usize = 20;

const COLUMNS: [(Status, &str); 4] = [
    (Status::Now, "Now"),
    (Status::Next, "Next"),
    (Status::Later, "Later"),
    (Status::Done, "Shipped"),
];

fn html(blocks: &[Block]) -> String {
    blocks.iter().map(Block::html).collect()
}

impl Board {
    fn line(&self, it: &Item, votes: Option<&std::collections::HashMap<String, i64>>) -> String {
        match votes {
            Some(v) => format!(
                "{} ({} votes)",
                it.title,
                v.get(&it.id).copied().unwrap_or(0)
            ),
            None => it.title.clone(),
        }
    }

    fn listing(&self, heading: String, items: &[Item]) -> Result<Vec<Block>> {
        let counts = if self.voting()? {
            Some(self.counts()?)
        } else {
            None
        };
        let mut out = vec![Block::Heading {
            level: 1,
            text: heading,
        }];
        for (status, label) in COLUMNS {
            let col: Vec<String> = items
                .iter()
                .filter(|i| i.status == status)
                .map(|i| self.line(i, counts.as_ref()))
                .collect();
            if col.is_empty() {
                continue;
            }
            out.push(Block::Heading {
                level: 2,
                text: label.into(),
            });
            out.push(Block::List {
                ordered: false,
                items: col,
            });
        }
        if out.len() == 1 {
            out.push(Block::Paragraph {
                text: "Nothing here yet.".into(),
            });
        }
        Ok(out)
    }

    /// The roadmap page as skin blocks (now / next / later / shipped).
    pub fn page_blocks(&self) -> Result<Vec<Block>> {
        self.listing("Roadmap".into(), &self.public_items()?)
    }

    /// The roadmap page HTML (all markup from the skin renderer).
    pub fn page(&self) -> Result<String> {
        Ok(html(&self.page_blocks()?))
    }

    /// Public items carrying `tag` (an invalid tag matches nothing).
    pub fn tagged(&self, tag: &str) -> Result<Vec<Item>> {
        let Some(key) = tag_key(tag) else {
            return Ok(Vec::new());
        };
        let mut v = self.public_items()?;
        v.retain(|i| i.tags.contains(&key));
        Ok(v)
    }

    /// The tag page HTML. The heading shows the normalised key, never raw input.
    pub fn tag_page(&self, tag: &str) -> Result<String> {
        let key = tag_key(tag).unwrap_or_default();
        Ok(html(
            &self.listing(format!("Roadmap: {key}"), &self.tagged(tag)?)?,
        ))
    }

    /// Case-insensitive title/tag search over public items, capped at [`SEARCH_CAP`].
    pub fn search(&self, q: &str) -> Result<Vec<Item>> {
        let q: String = q
            .chars()
            .take(MAX_QUERY)
            .collect::<String>()
            .trim()
            .to_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let mut v = self.public_items()?;
        v.retain(|i| i.title.to_lowercase().contains(&q) || i.tags.iter().any(|t| t == &q));
        v.truncate(SEARCH_CAP);
        Ok(v)
    }
}
