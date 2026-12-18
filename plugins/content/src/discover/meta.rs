//! W4-05: content nodes as sdk [`Metadata`]. Only visible nodes become a [`Listing`]
//! (same query as every discover output); `home` is canonical `/`, posts are articles.

use lilith_sdk::meta::{Kind, Listed, Metadata};
use lilith_store::Conn;

use super::{doc, visible, Entry, Result};

/// One visible node with its summary.
#[derive(Debug, Clone)]
pub struct Listing {
    pub entry: Entry,
    pub summary: String,
}

impl Metadata for Listing {
    fn title(&self) -> &str {
        &self.entry.title
    }
    fn description(&self) -> &str {
        &self.summary
    }
    fn canonical(&self) -> String {
        match self.entry.path.as_str() {
            "home" => "/".into(),
            p => format!("/{p}"),
        }
    }
    fn published(&self) -> Option<i64> {
        Some(self.entry.published)
    }
    fn updated(&self) -> Option<i64> {
        Some(self.entry.updated)
    }
    fn kind(&self) -> Kind {
        match self.entry.kind.as_str() {
            "post" => Kind::Article,
            "area" | "section" => Kind::Collection,
            _ => Kind::Page,
        }
    }
}

/// Every visible node as a listing row, in slug-path order.
pub fn listings(c: &Conn<'_>) -> Result<Vec<Listed>> {
    let mut out = Vec::new();
    for entry in visible(c)? {
        let (summary, _) = doc(c, &entry.id)?;
        out.push(Listed::of(&Listing { entry, summary }));
    }
    Ok(out)
}
