//! Votes and reactions (card N7-02) on comments and content nodes, by id. Per section
//! (nearest ancestor wins, like the comments switch) votes are off, up-only or up/down
//! and reactions are a chosen subset of an emoji-shortcode allowlist. One row per
//! member and target: voting the same value again toggles off (value 0), the opposite
//! value switches; nothing is ever deleted. No self-votes on a comment. The target's
//! counters are recounted from its rows inside the vote's own transaction;
//! [`Votes::recount`] rebuilds every counter from the rows and logs repairs.
//!
//! Sanctions (N7-04): a banned member is refused. A shadow-limited member's vote is
//! stored with `shadow = 1` and never counted publicly (they still see their own
//! state), so the limit stays invisible to them.

mod cast;
mod config;
mod count;
mod rank;

use std::fmt;
use std::sync::Arc;

pub use config::{Mode, ALLOWED};
pub use count::Tally;
pub use rank::{controversial, hot, hot_rank, wilson_lower, Rank};

use lilith_store::{params, Conn};

use crate::comments::{Comments, Error, Limiter, Result};

/// What a vote or reaction is on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Comment(String),
    Node(String),
}

impl Target {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Comment(_) => "comment",
            Self::Node(_) => "node",
        }
    }
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Comment(s) | Self::Node(s) => s,
        }
    }
}

/// The votes handle over the host's [`Comments`] (same store, clock, lineage and
/// member ports). Cheap to clone.
#[derive(Clone)]
pub struct Votes {
    comments: Comments,
    limiter: Arc<Limiter>,
}

impl fmt::Debug for Votes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Votes").finish_non_exhaustive()
    }
}

impl Votes {
    /// Votes over `comments`. Votes plus reactions: 30 per member a minute.
    pub fn new(comments: Comments) -> Self {
        let limiter = Arc::new(Limiter::new(30, 60_000, comments.ports.clock.clone()));
        Self { comments, limiter }
    }

    /// Replace the vote/reaction rate limiter.
    pub fn with_limiter(mut self, l: Limiter) -> Self {
        self.limiter = Arc::new(l);
        self
    }

    /// The section a target lives in (node + ancestors). A comment must exist, be
    /// public (not held, shadowed or hidden) and not deleted.
    fn lineage(&self, t: &Target) -> Result<Vec<String>> {
        let node = match t {
            Target::Node(n) => n.clone(),
            Target::Comment(id) => {
                let row: Option<(String, String, i64, Option<i64>)> = self.comments.read(|c| {
                    Ok(c.opt(
                        "SELECT node_id, status, shadow, COALESCE(hidden_at, deleted_at)
                         FROM community_comments WHERE id = ?1",
                        params![id],
                    )?)
                })?;
                match row {
                    Some((n, s, 0, None)) if s == "visible" => n,
                    _ => return Err(Error::NoComment(id.clone())),
                }
            }
        };
        self.comments.lineage(&node)
    }
}

/// Newest sanction row of `kind` for `member` in force at `now` (N7-04 table; same
/// rule as moderation: newest row decides, in force while now < expires_at).
fn sanctioned(c: &Conn<'_>, member: &str, kind: &str, now: i64) -> Result<bool> {
    let row: Option<(i64, Option<i64>)> = c.opt(
        "SELECT active, expires_at FROM community_sanctions
         WHERE member_id = ?1 AND kind = ?2 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![member, kind],
    )?;
    Ok(matches!(row, Some((1, exp)) if exp.is_none_or(|e| now < e)))
}
