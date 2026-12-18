//! Results per viewer (visibility rules) from the cached counts, the viewer's own
//! ballot, and [`Polls::recount`]: rebuild every count from the ballot rows (non-shadow
//! ones), fix drift by upsert and log each fix to `community_counter_repairs`.

use std::collections::{BTreeMap, BTreeSet};

use lilith_store::params;

use super::{Poll, PollResult, Polls, Viewer, Visibility};
use crate::comments::Result;

/// Public counts on one poll.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Results {
    /// Picks per option, in option order.
    pub counts: Vec<i64>,
    /// Ballots counted.
    pub ballots: i64,
}

const TRUTH: &str = "
    SELECT b.poll_id, CAST(j.value AS INTEGER), COUNT(*)
      FROM community_poll_ballots b, json_each(b.picks) j
     WHERE b.shadow = 0 GROUP BY b.poll_id, CAST(j.value AS INTEGER)
    UNION ALL
    SELECT poll_id, -1, COUNT(*) FROM community_poll_ballots
     WHERE shadow = 0 GROUP BY poll_id";

fn who(v: Viewer<'_>) -> Option<(&'static str, &str)> {
    match v {
        Viewer::Anonymous => None,
        Viewer::Member(m) => Some(("member", m)),
        Viewer::Guest(g) => Some(("guest", g)),
    }
}

impl Polls {
    /// The viewer's own stored picks (shadowed or not); `None` = no ballot.
    pub fn ballot_of(&self, id: &str, viewer: Viewer<'_>) -> PollResult<Option<Vec<u16>>> {
        let Some((kind, voter)) = who(viewer).filter(|(_, v)| !v.is_empty()) else {
            return Ok(None);
        };
        let row: Option<(String,)> = self.comments.read(|c| {
            Ok(c.opt(
                "SELECT picks FROM community_poll_ballots
                 WHERE poll_id = ?1 AND voter_kind = ?2 AND voter_id = ?3",
                params![id, kind, voter],
            )?)
        })?;
        Ok(row.map(|(p,)| serde_json::from_str(&p).unwrap_or_default()))
    }

    /// Whether `viewer` may see `p`'s results now.
    pub fn can_see(&self, p: &Poll, viewer: Viewer<'_>) -> PollResult<bool> {
        let closed = p.closed_at(self.now());
        Ok(match p.visibility {
            Visibility::Always => true,
            Visibility::AfterClose => closed,
            Visibility::AfterVote => closed || self.ballot_of(&p.id, viewer)?.is_some(),
        })
    }

    /// `p`'s results as `viewer` may see them; `None` while hidden from them.
    pub fn results_for(&self, p: &Poll, viewer: Viewer<'_>) -> PollResult<Option<Results>> {
        if !self.can_see(p, viewer)? {
            return Ok(None);
        }
        let rows: Vec<(i64, i64)> = self.comments.read(|c| {
            Ok(c.all(
                "SELECT option, n FROM community_poll_counts WHERE poll_id = ?1",
                params![p.id],
            )?)
        })?;
        let mut out = Results {
            counts: vec![0; p.options.len()],
            ballots: 0,
        };
        for (o, n) in rows {
            match usize::try_from(o) {
                Ok(i) if i < out.counts.len() => out.counts[i] = n,
                _ if o == -1 => out.ballots = n,
                _ => {}
            }
        }
        Ok(Some(out))
    }

    /// Recompute every count from the ballots; repair and log drift. Returns the
    /// number of counts repaired (0 when the cache was exact).
    pub fn recount(&self) -> Result<u32> {
        let now = self.now();
        self.comments.write(|c| {
            let map = |rows: Vec<(String, i64, i64)>| -> BTreeMap<(String, i64), i64> {
                rows.into_iter().map(|(p, o, n)| ((p, o), n)).collect()
            };
            let truth = map(c.all(TRUTH, [])?);
            let cached = map(c.all("SELECT poll_id, option, n FROM community_poll_counts", [])?);
            let mut fixed = 0u32;
            let keys: BTreeSet<_> = truth.keys().chain(cached.keys()).cloned().collect();
            for key in keys {
                let want = truth.get(&key).copied().unwrap_or(0);
                let was = cached.get(&key).copied().unwrap_or(0);
                if want == was {
                    continue;
                }
                let (poll, opt) = &key;
                c.execute(
                    "INSERT INTO community_poll_counts (poll_id, option, n) VALUES (?1, ?2, ?3)
                     ON CONFLICT (poll_id, option) DO UPDATE SET n = excluded.n",
                    params![poll, opt, want],
                )?;
                c.execute(
                    "INSERT INTO community_counter_repairs
                     (target_kind, target_id, key, was, fixed, at)
                     VALUES ('poll', ?1, ?2, ?3, ?4, ?5)",
                    params![poll, format!("o:{opt}"), was, want, now],
                )?;
                fixed += 1;
            }
            Ok(fixed)
        })
    }
}
