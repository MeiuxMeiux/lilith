//! The watch list. `add` makes the watch and one cursor per kind; adding again with an
//! earlier `since` starts a fresh pass down to it (rows upsert, nothing is lost);
//! `pause` is the only removal and keeps every row.

use lilith_store::params;
use serde::Serialize;

use crate::item::{valid_community, Kind};
use crate::{Archive, Error, Result};

/// One watched community and its backfill state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Watch {
    pub community: String,
    pub since: i64,
    pub source: String,
    pub reason: String,
    pub paused: bool,
    /// Kinds whose current pass is finished.
    pub done: Vec<String>,
    /// Rows stored for this community (a page re-asks its oldest tie; upserts absorb it).
    pub items: i64,
    pub last_error: String,
}

/// The watch list over the archive's handle.
#[derive(Debug, Clone)]
pub struct Watches(pub Archive);

const ADD: &str = "INSERT INTO dantalion_watches (community, since, source, reason, added_at,
    updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)
    ON CONFLICT (community) DO UPDATE SET source = excluded.source, paused = 0,
      reason = CASE WHEN excluded.reason = '' THEN reason ELSE excluded.reason END,
      since = min(since, excluded.since), updated_at = excluded.updated_at";

const CURSOR: &str = "INSERT INTO dantalion_cursors (community, kind, floor) VALUES (?1, ?2, ?3)
    ON CONFLICT (community, kind) DO NOTHING";

const REOPEN: &str = "UPDATE dantalion_cursors SET before = NULL, top = NULL, done_at = NULL,
    floor = ?2, retry_at = 0, failures = 0 WHERE community = ?1";

const LIST: &str = "SELECT json_array(w.community, w.since, w.source, w.reason, w.paused,
      (SELECT json_group_array(kind) FROM dantalion_cursors c
        WHERE c.community = w.community AND c.done_at IS NOT NULL),
      (SELECT count(*) FROM dantalion_items i WHERE i.community = w.community),
      (SELECT coalesce(max(last_error), '') FROM dantalion_cursors c
        WHERE c.community = w.community))
    FROM dantalion_watches w ORDER BY w.community";

type Row = (String, i64, String, String, i64, String, i64, String);

impl Watches {
    /// Watch `community` from `since` (unix seconds) through `source`.
    pub fn add(&self, community: &str, since: i64, source: &str, reason: &str) -> Result<()> {
        if !valid_community(community) {
            return Err(Error::Invalid(format!("community {community:?}")));
        }
        if since < 0 || source.is_empty() || reason.len() > 200 {
            return Err(Error::Invalid("since, source or reason".into()));
        }
        let now = self.0.now();
        let old = "SELECT since FROM dantalion_watches WHERE community = ?1";
        self.0.store.write(|c| {
            let was: Option<(i64,)> = c.opt(old, [community])?;
            c.execute(ADD, params![community, since, source, reason, now])?;
            for k in Kind::ALL {
                c.execute(CURSOR, params![community, k.as_str(), since])?;
            }
            if was.is_some_and(|(w,)| since < w) {
                c.execute(REOPEN, params![community, since])?;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// Stop fetching `community`; its rows and cursors stay. True when it was watched.
    pub fn pause(&self, community: &str) -> Result<bool> {
        self.set_paused(community, true)
    }

    /// Fetch `community` again from where its cursors stopped.
    pub fn resume(&self, community: &str) -> Result<bool> {
        self.set_paused(community, false)
    }

    fn set_paused(&self, community: &str, on: bool) -> Result<bool> {
        let now = self.0.now();
        let q = "UPDATE dantalion_watches SET paused = ?2, updated_at = ?3 WHERE community = ?1";
        Ok(self
            .0
            .store
            .write(|c| c.execute(q, params![community, on, now]))?
            == 1)
    }

    /// Every watch, by community.
    pub fn list(&self) -> Result<Vec<Watch>> {
        let v: Vec<(String,)> = self.0.store.read(|c| c.all(LIST, []))?;
        let parse = |(j,): &(String,)| serde_json::from_str::<Row>(j).ok();
        Ok(v.iter()
            .filter_map(parse)
            .map(
                |(community, since, source, reason, paused, done, items, last_error)| Watch {
                    community,
                    since,
                    source,
                    reason,
                    paused: paused != 0,
                    done: serde_json::from_str(&done).unwrap_or_default(),
                    items,
                    last_error,
                },
            )
            .collect())
    }
}
