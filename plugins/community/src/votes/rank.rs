//! Ranking by the cached counters. Pure scores: [`hot`] (score / (age_hours + 2)^1.5,
//! read off the host clock, so a frozen clock gives one fixed order), [`wilson_lower`]
//! (95% lower bound on the up share, `Best`) and [`controversial`] (many votes, evenly
//! split). `New`/`Old` sort by time, `Top` by score. Ties: newer first, then id.

use lilith_store::params;

use super::{Target, Votes};
use crate::comments::Result;

/// A ranking mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    Best,
    Top,
    New,
    Old,
    Hot,
    Controversial,
}

impl Rank {
    /// `best|top|new|old|hot|controversial`; anything else is `None`.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "best" => Self::Best,
            "top" => Self::Top,
            "new" => Self::New,
            "old" => Self::Old,
            "hot" => Self::Hot,
            "controversial" => Self::Controversial,
            _ => return None,
        })
    }

    /// Sort key for an item (higher first): `up`, `down`, created ms, now ms.
    pub fn key(self, up: i64, down: i64, created: i64, now: i64) -> f64 {
        #[allow(clippy::cast_precision_loss)] // ms times and vote counts fit f64 exactly
        match self {
            Self::Best => wilson_lower(up, down),
            Self::Top => (up - down) as f64,
            Self::New => created as f64,
            Self::Old => -(created as f64),
            Self::Hot => hot_rank(up - down, created, now),
            Self::Controversial => controversial(up, down),
        }
    }
}

/// Hot score at `now` for `score` points on an item created at `created` (ms).
pub fn hot(score: i64, created: i64, now: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // ms ages and vote counts fit f64 exactly
    let (s, age_h) = (score as f64, (now - created).max(0) as f64 / 3_600_000.0);
    s / (age_h + 2.0).powf(1.5)
}

/// [`hot`] under the card's name.
pub fn hot_rank(score: i64, created: i64, now: i64) -> f64 {
    hot(score, created, now)
}

/// Wilson score interval lower bound (z = 1.96, 95%) on the up share; 0 with no votes.
pub fn wilson_lower(up: i64, down: i64) -> f64 {
    let (up, down) = (up.max(0), down.max(0));
    if up + down == 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let (n, p) = ((up + down) as f64, up as f64 / (up + down) as f64);
    let z2 = 1.96_f64 * 1.96;
    let centre = p + z2 / (2.0 * n);
    let spread = 1.96 * ((p * (1.0 - p) + z2 / (4.0 * n)) / n).sqrt();
    ((centre - spread) / (1.0 + z2 / n)).clamp(0.0, 1.0)
}

/// (up + down)^(minority / majority): 0 unless both sides voted; for a fixed total it
/// peaks when the split is even.
pub fn controversial(up: i64, down: i64) -> f64 {
    let (up, down) = (up.max(0), down.max(0));
    if up == 0 || down == 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let (lo, hi) = (up.min(down) as f64, up.max(down) as f64);
    (lo + hi).powf(lo / hi)
}

impl Votes {
    /// Order `items` (target, created ms) by `mode`. The host supplies the candidates
    /// (child nodes from content, comments from a thread).
    pub fn rank(&self, items: &[(Target, i64)], mode: Rank) -> Result<Vec<Target>> {
        let now = self.comments.now();
        let mut scored = Vec::with_capacity(items.len());
        for (t, created) in items {
            let n = self.tally(t)?;
            scored.push((t, *created, mode.key(n.up, n.down, *created, now)));
        }
        scored.sort_by(|a, b| {
            b.2.total_cmp(&a.2)
                .then(b.1.cmp(&a.1))
                .then_with(|| a.0.id().cmp(b.0.id()))
        });
        Ok(scored.into_iter().map(|(t, _, _)| t.clone()).collect())
    }

    /// The public comments on `node` (not held, shadowed, hidden or deleted), ranked.
    pub fn rank_comments(&self, node: &str, mode: Rank) -> Result<Vec<String>> {
        let rows: Vec<(String, i64)> = self.comments.read(|c| {
            Ok(c.all(
                "SELECT id, created_at FROM community_comments WHERE node_id = ?1
                 AND status = 'visible' AND shadow = 0 AND hidden_at IS NULL
                 AND deleted_at IS NULL",
                params![node],
            )?)
        })?;
        let items: Vec<_> = rows
            .into_iter()
            .map(|(id, at)| (Target::Comment(id), at))
            .collect();
        Ok(self
            .rank(&items, mode)?
            .into_iter()
            .map(|t| t.id().to_owned())
            .collect())
    }
}
