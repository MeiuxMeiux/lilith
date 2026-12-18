//! Edits and soft delete. An edit is the author's, inside the live edit window; the
//! prior body goes to `community_revisions` first (append-only). Delete scrubs body,
//! mentions and every revision by UPDATE to the tombstone; the row and its children
//! stay so the thread keeps its shape. No DELETE statement exists here.

use lilith_store::{params, Conn};
use serde_json::Value;

use super::body::{Body, TOMBSTONE};
use super::config::edit_ms_in;
use super::{Comments, Error, Result};

/// One prior version of a comment body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub rev: i64,
    pub body: Body,
    pub created_at: i64,
}

/// (author, created_at, deleted_at)
type Row = (String, i64, Option<i64>);

fn row(c: &Conn<'_>, id: &str) -> Result<Row> {
    c.opt(
        "SELECT author_id, created_at, deleted_at
         FROM community_comments WHERE id = ?1",
        params![id],
    )?
    .ok_or_else(|| Error::NoComment(id.into()))
}

fn tombstone() -> String {
    Body::from_json("[]").to_json()
}

impl Comments {
    /// Replace the body of `author`'s comment while the edit window is open.
    pub fn edit(&self, id: &str, author: &str, body: &Value) -> Result<()> {
        if author.is_empty() || !(self.ports.is_member)(author) {
            return Err(Error::NotMember);
        }
        let body = Body::parse(body)?;
        let mentions = serde_json::to_string(&body.mentions(&self.ports.resolve))
            .map_err(|_| Error::Bad("mentions"))?;
        let now = self.now();
        self.write(|c| {
            let (who, created, deleted) = row(c, id)?;
            if who != author {
                return Err(Error::NotAuthor);
            }
            if deleted.is_some() {
                return Err(Error::Deleted);
            }
            if now - created > edit_ms_in(c)? {
                return Err(Error::EditClosed);
            }
            c.execute(
                "INSERT INTO community_revisions (comment_id, rev, body, mentions, created_at)
                 SELECT id, (SELECT COALESCE(MAX(rev), 0) + 1 FROM community_revisions
                 WHERE comment_id = ?1), body, mentions, ?2
                 FROM community_comments WHERE id = ?1",
                params![id, now],
            )?;
            c.execute(
                "UPDATE community_comments SET body = ?2, mentions = ?3, edited_at = ?4
                 WHERE id = ?1",
                params![id, body.to_json(), mentions, now],
            )?;
            Ok(())
        })
    }

    /// The author deletes their own comment (soft: scrubbed, shape kept).
    pub fn delete(&self, id: &str, author: &str) -> Result<()> {
        self.write(|c| {
            if row(c, id)?.0 != author || author.is_empty() {
                return Err(Error::NotAuthor);
            }
            scrub_in(c, id, self.now())
        })
    }

    /// Scrub any comment (host-only: moderation or account scrub; the host checks
    /// the permission). Idempotent.
    pub fn scrub(&self, id: &str) -> Result<()> {
        self.write(|c| {
            row(c, id)?;
            scrub_in(c, id, self.now())
        })
    }

    /// Prior versions of a comment, oldest first (scrubbed ones read as tombstones).
    pub fn revisions(&self, id: &str) -> Result<Vec<Revision>> {
        self.read(|c| {
            row(c, id)?;
            let rows: Vec<(i64, String, i64)> = c.all(
                "SELECT rev, body, created_at FROM community_revisions
                 WHERE comment_id = ?1 ORDER BY rev",
                params![id],
            )?;
            Ok(rows
                .into_iter()
                .map(|(rev, b, created_at)| Revision {
                    rev,
                    body: Body::from_json(&b),
                    created_at,
                })
                .collect())
        })
    }
}

fn scrub_in(c: &Conn<'_>, id: &str, now: i64) -> Result<()> {
    let t = tombstone();
    debug_assert!(t.contains(TOMBSTONE));
    c.execute(
        "UPDATE community_comments SET body = ?2, mentions = '[]',
         deleted_at = COALESCE(deleted_at, ?3) WHERE id = ?1",
        params![id, t, now],
    )?;
    c.execute(
        "UPDATE community_revisions SET body = ?2, mentions = '[]' WHERE comment_id = ?1",
        params![id, t],
    )?;
    Ok(())
}
