//! The item row type and its column list.

use rusqlite::Row;
use serde::Serialize;

use crate::card::Status;

/// One roadmap item (a row of `roadmap_items`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: String,
    #[serde(skip)]
    pub source: String,
    pub title: String,
    pub status: Status,
    #[serde(skip)]
    pub public: bool,
    pub tags: Vec<String>,
    pub updated_at: i64,
}

impl lilith_store::FromRow for Item {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let status: String = r.get(3)?;
        let vis: String = r.get(4)?;
        let tags: String = r.get(5)?;
        Ok(Self {
            id: r.get(0)?,
            source: r.get(1)?,
            title: r.get(2)?,
            // CHECK constraint keeps status in the set; Later is a safe fallback.
            status: Status::parse(&status).unwrap_or(Status::Later),
            public: vis == "public",
            tags: tags
                .split(',')
                .filter(|t| !t.is_empty())
                .map(Into::into)
                .collect(),
            updated_at: r.get(6)?,
        })
    }
}

pub(crate) const COLS: &str = "id, source, title, status, visibility, tags, updated_at";
