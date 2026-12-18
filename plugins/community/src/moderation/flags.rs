//! Member flags (reports) and the moderation queue. A flag needs a live member, a
//! known reason and a live comment; one per member per comment (a repeat is
//! [`Error::Duplicate`]), rate-limited per member. The queue lists held comments and
//! comments with open flags; approve or hide resolves the flags (UPDATE, never DELETE).

use lilith_store::params;

use super::excerpt::excerpt;
use crate::comments::{Comments, Error, Result};

/// Reasons a member can give.
pub const REASONS: [&str; 4] = ["spam", "abuse", "off_topic", "other"];

/// One queue entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    pub comment: String,
    pub node: String,
    pub author: String,
    pub held: bool,
    pub open_flags: i64,
    /// The body as plain text, folded and capped (see [`super::excerpt()`]).
    pub excerpt: String,
    /// Distinct open reasons, sorted.
    pub reasons: Vec<String>,
}

type Row = (
    String,
    String,
    String,
    String,
    i64,
    Option<String>,
    String,
    bool,
);

impl Comments {
    /// `member` reports `comment` for `reason` (one of [`REASONS`]) with an optional note
    /// (<= 280 characters, shown to moderators only).
    pub fn flag(&self, member: &str, comment: &str, reason: &str, note: &str) -> Result<()> {
        let m = self.mods()?;
        if member.is_empty() || !(self.ports.is_member)(member) {
            return Err(Error::NotMember);
        }
        if !REASONS.contains(&reason) {
            return Err(Error::Bad("unknown flag reason"));
        }
        if note.chars().count() > 280 {
            return Err(Error::Bad("note too long"));
        }
        if !m.flags.admit(member) {
            return Err(Error::RateLimited);
        }
        let now = self.now();
        self.write(|c| {
            let row: Option<(String, Option<i64>)> = c.opt(
                "SELECT author_id, deleted_at FROM community_comments WHERE id = ?1",
                params![comment],
            )?;
            match row {
                None => return Err(Error::NoComment(comment.into())),
                Some((_, Some(_))) => return Err(Error::Deleted),
                Some((a, None)) if a == member => return Err(Error::Bad("own comment")),
                Some(_) => {}
            }
            let n = c.execute(
                "INSERT INTO community_flags (comment_id, member_id, reason, note, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
                params![comment, member, reason, note.trim(), now],
            )?;
            if n == 0 {
                return Err(Error::Duplicate);
            }
            Ok(())
        })
    }

    /// The moderation queue (moderators only): held or flagged, not hidden or deleted.
    pub fn queue(&self, actor: &str) -> Result<Vec<QueueItem>> {
        self.moderator(actor)?;
        let rows: Vec<(String,)> = self.read(|c| {
            Ok(c.all(
                "SELECT json_array(m.id, m.node_id, m.author_id, m.status,
                   (SELECT COUNT(*) FROM community_flags f
                     WHERE f.comment_id = m.id AND f.resolved_at IS NULL),
                   (SELECT group_concat(DISTINCT f.reason) FROM community_flags f
                     WHERE f.comment_id = m.id AND f.resolved_at IS NULL),
                   m.body, json(CASE WHEN m.hidden_at IS NULL AND m.deleted_at IS NULL
                     THEN 'false' ELSE 'true' END))
                 FROM community_comments m
                 WHERE m.hidden_at IS NULL AND m.deleted_at IS NULL AND (m.status = 'held'
                   OR EXISTS (SELECT 1 FROM community_flags f
                     WHERE f.comment_id = m.id AND f.resolved_at IS NULL))
                 ORDER BY m.rowid",
                [],
            )?)
        })?;
        Ok(rows
            .iter()
            .filter_map(|(j,)| serde_json::from_str::<Row>(j).ok())
            .map(
                |(comment, node, author, status, open_flags, rs, body, gone)| {
                    let mut reasons: Vec<String> = rs
                        .unwrap_or_default()
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(Into::into)
                        .collect();
                    reasons.sort();
                    QueueItem {
                        comment,
                        node,
                        author,
                        held: status == "held",
                        open_flags,
                        excerpt: excerpt(&body, gone),
                        reasons,
                    }
                },
            )
            .collect())
    }
}
