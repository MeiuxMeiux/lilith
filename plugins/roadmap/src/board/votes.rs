//! Optional voting: off by default (no settings row). One vote per member account per
//! item (primary key), members only (live check), rate-limited, public items only.
//! Counts are computed live from `roadmap_votes`, and only votes whose account still
//! passes the live member check count (a deleted account's vote drops out; the row stays).

use std::collections::{HashMap, HashSet};

use lilith_store::params;

use super::{Board, Error, Result};

const VOTING: &str = "voting";

impl Board {
    /// Whether voting is on (read live).
    pub fn voting(&self) -> Result<bool> {
        self.read(|c| {
            let v: Option<(String,)> = c.opt(
                "SELECT value FROM roadmap_settings WHERE key = ?1",
                params![VOTING],
            )?;
            Ok(v.is_some_and(|(v,)| v == "on"))
        })
    }

    /// Turn voting on or off (admin; the host checks the permission). Votes are kept.
    pub fn set_voting(&self, on: bool) -> Result<()> {
        let v = if on { "on" } else { "off" };
        self.write(|c| {
            c.execute(
                "INSERT INTO roadmap_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![VOTING, v],
            )?;
            Ok(())
        })
    }

    /// Cast `member_id`'s vote on a public item.
    pub fn vote(&self, item: &str, member_id: &str) -> Result<()> {
        if !self.voting()? {
            return Err(Error::VotingOff);
        }
        if member_id.is_empty() || !(self.is_member)(member_id) {
            return Err(Error::NotMember);
        }
        if !self.limiter.admit(member_id) {
            return Err(Error::RateLimited);
        }
        let now = (self.clock)();
        self.write(|c| {
            let ok: Option<(String,)> = c.opt(
                "SELECT id FROM roadmap_items
                 WHERE id = ?1 AND visibility = 'public' AND status != 'archived'",
                params![item],
            )?;
            if ok.is_none() {
                return Err(Error::NoItem(item.into()));
            }
            let n = c.execute(
                "INSERT INTO roadmap_votes (item_id, member_id, created_at)
                 VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
                params![item, member_id, now],
            )?;
            if n == 0 {
                return Err(Error::Duplicate);
            }
            Ok(())
        })
    }

    /// Live vote counts per item id (items with no live votes are absent).
    pub fn counts(&self) -> Result<HashMap<String, i64>> {
        let rows: Vec<(String, String)> =
            self.read(|c| Ok(c.all("SELECT item_id, member_id FROM roadmap_votes", [])?))?;
        let (mut live, mut out) = (HashMap::new(), HashMap::new());
        for (item, member) in rows {
            let ok = *live
                .entry(member)
                .or_insert_with_key(|m: &String| (self.is_member)(m));
            if ok {
                *out.entry(item).or_insert(0) += 1;
            }
        }
        Ok(out)
    }

    /// Item ids `member_id` has voted on.
    pub fn voted(&self, member_id: &str) -> Result<HashSet<String>> {
        self.read(|c| {
            let rows: Vec<(String,)> = c.all(
                "SELECT item_id FROM roadmap_votes WHERE member_id = ?1",
                params![member_id],
            )?;
            Ok(rows.into_iter().map(|(i,)| i).collect())
        })
    }
}
