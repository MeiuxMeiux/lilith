//! Reading the cached counters, and [`Votes::recount`]: rebuild every counter from the
//! vote and reaction rows (public, non-shadow ones), fix any drift by upsert and log
//! each fix to `community_counter_repairs` (append-only). Nothing is deleted.

use std::collections::{BTreeMap, BTreeSet};

use lilith_store::{params, Conn};

use super::{Target, Votes};
use crate::comments::Result;

/// The public counts on one target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub up: i64,
    pub down: i64,
    /// up - down.
    pub score: i64,
    /// (shortcode, count), shortcode order, zero counts left out.
    pub reactions: Vec<(String, i64)>,
}

/// (kind, id, key) -> n.
type Counts = BTreeMap<(String, String, String), i64>;

const TRUTH: &str = "
    SELECT target_kind, target_id, 'up', COUNT(*) FROM community_votes
     WHERE value = 1 AND shadow = 0 GROUP BY target_kind, target_id
    UNION ALL
    SELECT target_kind, target_id, 'down', COUNT(*) FROM community_votes
     WHERE value = -1 AND shadow = 0 GROUP BY target_kind, target_id
    UNION ALL
    SELECT target_kind, target_id, 'r:' || code, COUNT(*) FROM community_reactions
     WHERE active = 1 AND shadow = 0 GROUP BY target_kind, target_id, code";

/// Recount `t`'s counters for `keys` ('up', 'down', 'r:<code>') from its public rows,
/// inside the caller's write transaction (W4-04: counters == rows after every write).
pub(super) fn settle(c: &Conn<'_>, t: &Target, keys: &[&str]) -> Result<()> {
    for key in keys {
        let (n,): (i64,) = match key.strip_prefix("r:") {
            Some(code) => c.one(
                "SELECT COUNT(*) FROM community_reactions WHERE target_kind = ?1
                 AND target_id = ?2 AND code = ?3 AND active = 1 AND shadow = 0",
                params![t.kind(), t.id(), code],
            )?,
            None => c.one(
                "SELECT COUNT(*) FROM community_votes WHERE target_kind = ?1
                 AND target_id = ?2 AND value = ?3 AND shadow = 0",
                params![t.kind(), t.id(), if *key == "up" { 1 } else { -1 }],
            )?,
        };
        c.execute(
            "INSERT INTO community_counters (target_kind, target_id, key, n)
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT (target_kind, target_id, key)
             DO UPDATE SET n = excluded.n",
            params![t.kind(), t.id(), key, n],
        )?;
    }
    Ok(())
}

impl Votes {
    /// The cached public counts on `t`.
    pub fn tally(&self, t: &Target) -> Result<Tally> {
        let rows: Vec<(String, i64)> = self.comments.read(|c| {
            Ok(c.all(
                "SELECT key, n FROM community_counters
                 WHERE target_kind = ?1 AND target_id = ?2 ORDER BY key",
                params![t.kind(), t.id()],
            )?)
        })?;
        let mut out = Tally::default();
        for (k, n) in rows {
            match k.as_str() {
                "up" => out.up = n,
                "down" => out.down = n,
                r => {
                    if let Some(code) = r.strip_prefix("r:").filter(|_| n != 0) {
                        out.reactions.push((code.into(), n));
                    }
                }
            }
        }
        out.score = out.up - out.down;
        Ok(out)
    }

    /// `member`'s own vote on `t` (-1, 0, 1), shadowed or not.
    pub fn vote_of(&self, member: &str, t: &Target) -> Result<i8> {
        let v: Option<(i64,)> = self.comments.read(|c| {
            Ok(c.opt(
                "SELECT value FROM community_votes
                 WHERE target_kind = ?1 AND target_id = ?2 AND member_id = ?3",
                params![t.kind(), t.id(), member],
            )?)
        })?;
        Ok(v.map_or(0, |(v,)| i8::try_from(v).unwrap_or(0)))
    }

    /// Recompute every counter from the rows; repair and log drift. Returns the
    /// number of counters repaired (0 when the cache was exact).
    pub fn recount(&self) -> Result<u32> {
        let now = self.comments.now();
        self.comments.write(|c| {
            let collect = |rows: Vec<(String, String, String, i64)>| -> Counts {
                rows.into_iter()
                    .map(|(a, b, k, n)| ((a, b, k), n))
                    .collect()
            };
            let truth = collect(c.all(TRUTH, [])?);
            let cached = collect(c.all(
                "SELECT target_kind, target_id, key, n FROM community_counters",
                [],
            )?);
            let mut fixed = 0u32;
            let keys: BTreeSet<_> = truth.keys().chain(cached.keys()).cloned().collect();
            for key in keys {
                let want = truth.get(&key).copied().unwrap_or(0);
                let was = cached.get(&key).copied().unwrap_or(0);
                if want == was {
                    continue;
                }
                let (kind, id, k) = &key;
                c.execute(
                    "INSERT INTO community_counters (target_kind, target_id, key, n)
                     VALUES (?1, ?2, ?3, ?4) ON CONFLICT (target_kind, target_id, key)
                     DO UPDATE SET n = excluded.n",
                    params![kind, id, k, want],
                )?;
                c.execute(
                    "INSERT INTO community_counter_repairs
                     (target_kind, target_id, key, was, fixed, at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![kind, id, k, was, want, now],
                )?;
                fixed += 1;
            }
            Ok(fixed)
        })
    }
}
