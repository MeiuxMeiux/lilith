//! Browse reads (W7-02): communities with counts, a community's threads newest first
//! (keyset paging by `created_at`), one thread with its comments oldest first.

use lilith_store::params;
use serde::Serialize;

use crate::row::{rows, ROW};
use crate::{Archive, ItemRow, Result};

/// Most rows one browse page returns.
pub const PAGE: i64 = 50;

/// One community and what the archive holds for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Community {
    pub community: String,
    pub posts: i64,
    pub comments: i64,
    pub newest: i64,
}

impl Archive {
    /// Every community with stored items, by name.
    pub fn communities(&self) -> Result<Vec<Community>> {
        let q = "SELECT community, sum(kind = 'post'), sum(kind = 'comment'), max(created_at)
                 FROM dantalion_items GROUP BY community ORDER BY community";
        let v: Vec<(String, i64, i64, i64)> = self.store.read(|c| c.all(q, ()))?;
        Ok(v.into_iter()
            .map(|(community, posts, comments, newest)| Community {
                community,
                posts,
                comments,
                newest,
            })
            .collect())
    }

    /// Posts in `community` older than `before` (exclusive; `None` = newest), newest first.
    pub fn threads(&self, community: &str, before: Option<i64>) -> Result<Vec<ItemRow>> {
        let q = format!(
            "{ROW} WHERE kind = 'post' AND community = ?1 AND (?2 IS NULL OR created_at < ?2)
             ORDER BY created_at DESC, id LIMIT ?3"
        );
        let v = self
            .store
            .read(|c| c.all(&q, params![community, before, PAGE]))?;
        Ok(rows(v))
    }

    /// A thread: its post (if stored) and up to 500 comments, oldest first.
    pub fn thread(&self, id: &str) -> Result<(Option<ItemRow>, Vec<ItemRow>)> {
        let q = format!(
            "{ROW} WHERE thread_id = ?1 AND kind = 'comment' ORDER BY created_at, id LIMIT 500"
        );
        let v = self.store.read(|c| c.all(&q, [id]))?;
        Ok((self.item(id)?, rows(v)))
    }
}
