//! Creating polls. The host checks the editor permission before
//! `create`; the poll hangs off an existing node (lineage port) and is immutable.

use lilith_store::{params, Ulid};

use super::{PollResult, Polls, Visibility, Voters};
use crate::comments::Error;

/// Most options a poll may have.
pub const MAX_OPTIONS: usize = 20;
const MAX_QUESTION: usize = 300;
const MAX_OPTION: usize = 200;

/// A poll to create.
#[derive(Debug, Clone)]
pub struct NewPoll {
    pub node: String,
    pub question: String,
    pub options: Vec<String>,
    /// 1 = single choice.
    pub max_picks: u16,
    /// Votes are refused from this instant (ms) on.
    pub closes_at: Option<i64>,
    pub visibility: Visibility,
    pub voters: Voters,
    /// Whether a voter may replace their ballot before close.
    pub allow_change: bool,
}

/// A poll as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poll {
    pub id: String,
    pub node: String,
    pub question: String,
    pub options: Vec<String>,
    pub max_picks: u16,
    pub closes_at: Option<i64>,
    pub visibility: Visibility,
    pub voters: Voters,
    pub allow_change: bool,
    pub created_at: i64,
}

impl Poll {
    /// Closed at `now` (the close instant itself is closed).
    pub fn closed_at(&self, now: i64) -> bool {
        self.closes_at.is_some_and(|c| now >= c)
    }
}

pub(super) const VIS: [(Visibility, &str); 3] = [
    (Visibility::Always, "always"),
    (Visibility::AfterVote, "after_vote"),
    (Visibility::AfterClose, "after_close"),
];

fn len_ok(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max
}

impl Polls {
    /// Create a poll on `n.node` as `by`; returns its id (the block reference).
    pub fn create(&self, by: &str, n: &NewPoll) -> PollResult<String> {
        let now = self.now();
        let bad = |m| Err(Error::Bad(m).into());
        if !len_ok(&n.question, MAX_QUESTION) {
            return bad("question must be 1..=300 characters");
        }
        if n.options.len() < 2 || n.options.len() > MAX_OPTIONS {
            return bad("a poll needs 2..=20 options");
        }
        if n.options.iter().any(|o| !len_ok(o, MAX_OPTION)) {
            return bad("each option must be 1..=200 characters");
        }
        if n.max_picks == 0 || usize::from(n.max_picks) > n.options.len() {
            return bad("max picks must be 1..=options");
        }
        match n.closes_at {
            Some(c) if c <= now => return bad("close time is in the past"),
            None if n.visibility == Visibility::AfterClose => {
                return bad("results after close need a close time")
            }
            _ => {}
        }
        self.comments.lineage(&n.node)?;
        let id = Ulid::new().to_string();
        let vis = VIS
            .iter()
            .find(|(v, _)| *v == n.visibility)
            .map_or("always", |v| v.1);
        let voters = if n.voters == Voters::Guest {
            "guest"
        } else {
            "member"
        };
        let opts = serde_json::to_string(&n.options).map_err(|_| Error::Bad("options"))?;
        self.comments.write(|c| {
            c.execute(
                "INSERT INTO community_polls (id, node_id, question, options, max_picks,
                 closes_at, visibility, voters, allow_change, created_by, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    n.node,
                    n.question,
                    opts,
                    n.max_picks,
                    n.closes_at,
                    vis,
                    voters,
                    i64::from(n.allow_change),
                    by,
                    now
                ],
            )?;
            Ok(())
        })?;
        Ok(id)
    }
}
