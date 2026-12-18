//! Reading a poll back. Wide rows pack `json_array(...)` into one TEXT column
//! (lilith-store FromRow covers 1-4 columns) and deserialize a tuple.

use lilith_store::params;

use super::create::VIS;
use super::{Poll, PollError, PollResult, Polls, Visibility, Voters};
use crate::comments::Error;

type Row = (
    String,
    String,
    String,
    String,
    u16,
    Option<i64>,
    String,
    String,
    i64,
    i64,
);

impl Polls {
    /// The poll `id`.
    pub fn get(&self, id: &str) -> PollResult<Poll> {
        let row: Option<(String,)> = self.comments.read(|c| {
            Ok(c.opt(
                "SELECT json_array(id, node_id, question, options, max_picks, closes_at,
                 visibility, voters, allow_change, created_at) FROM community_polls
                 WHERE id = ?1",
                params![id],
            )?)
        })?;
        let (json,) = row.ok_or_else(|| PollError::NoPoll(id.into()))?;
        let corrupt = || Error::Bad("corrupt poll row");
        let r: Row = serde_json::from_str(&json).map_err(|_| corrupt())?;
        Ok(Poll {
            options: serde_json::from_str(&r.3).map_err(|_| corrupt())?,
            id: r.0,
            node: r.1,
            question: r.2,
            max_picks: r.4,
            closes_at: r.5,
            visibility: VIS
                .iter()
                .find(|v| v.1 == r.6)
                .map_or(Visibility::AfterClose, |v| v.0),
            voters: if r.7 == "guest" {
                Voters::Guest
            } else {
                Voters::Member
            },
            allow_change: r.8 == 1,
            created_at: r.9,
        })
    }
}
