//! Delivery. [`Notify::deliver`] is idempotent and reads the comment's current state:
//! only a public comment (visible, not hidden, not shadow, not deleted) by an author
//! with no ban or shadow limit in force notifies. The post, edit and approve wrappers
//! call it after the comments action, so a held comment notifies on approval and an
//! edit only reaches newly mentioned members (the unique key absorbs the rest).

use lilith_store::{params, Conn, Ulid};
use serde_json::Value;

use super::prefs::mode_in;
use super::{sanctioned, Kind, Notify, Pref};
use crate::comments::{Error, NewComment, Result};

/// (node, parent, author, mentions JSON, public?) of one comment.
type Row = (String, Option<String>, String, String, bool);

fn row(c: &Conn<'_>, id: &str) -> Result<Row> {
    let (j,): (String,) = c
        .opt(
            "SELECT json_array(node_id, parent_id, author_id, mentions,
             status = 'visible' AND shadow = 0 AND hidden_at IS NULL AND deleted_at IS NULL)
             FROM community_comments WHERE id = ?1",
            params![id],
        )?
        .ok_or_else(|| Error::NoComment(id.into()))?;
    let (node, parent, author, mentions, public): (String, Option<String>, String, String, i64) =
        serde_json::from_str(&j).map_err(|_| Error::Bad("comment row"))?;
    Ok((node, parent, author, mentions, public == 1))
}

/// The live author of `parent` when it is not deleted.
fn parent_author(c: &Conn<'_>, parent: &str) -> Result<Option<String>> {
    let r: Option<(String,)> = c.opt(
        "SELECT author_id FROM community_comments WHERE id = ?1 AND deleted_at IS NULL",
        params![parent],
    )?;
    Ok(r.map(|(a,)| a))
}

impl Notify {
    /// Create the notifications `comment` is due; returns how many rows were new.
    pub fn deliver(&self, comment: &str) -> Result<usize> {
        let cm = &self.comments;
        let now = cm.now();
        let is_member = cm.ports.is_member.clone();
        cm.write(|c| {
            let (node, parent, author, mentions, public) = row(c, comment)?;
            if !public
                || sanctioned(c, &author, "ban", now)?
                || sanctioned(c, &author, "shadow", now)?
            {
                return Ok(0);
            }
            let mut due: Vec<(String, Kind)> = Vec::new();
            if let Some(p) = parent.as_deref() {
                if let Some(a) = parent_author(c, p)? {
                    due.push((a, Kind::Reply));
                }
            }
            let ids: Vec<String> = serde_json::from_str(&mentions).unwrap_or_default();
            due.extend(ids.into_iter().map(|m| (m, Kind::Mention)));
            let mut made = 0;
            for (member, kind) in due {
                if member == author || member.is_empty() || !is_member(&member) {
                    continue;
                }
                let (mode, consent) = mode_in(c, &member)?;
                if mode == Pref::Off {
                    continue;
                }
                let digest = mode == Pref::Digest && consent;
                made += c.execute(
                    "INSERT OR IGNORE INTO community_notifications
                     (id, member_id, kind, comment_id, actor_id, node_id, created_at, digest)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        Ulid::new().to_string(),
                        member,
                        kind.as_str(),
                        comment,
                        author,
                        node,
                        now,
                        i64::from(digest)
                    ],
                )?;
            }
            Ok(made)
        })
    }

    /// Post through comments, then deliver; returns the comment id.
    pub fn post(&self, n: &NewComment) -> Result<String> {
        let id = self.comments.post(n)?;
        self.deliver(&id)?;
        Ok(id)
    }

    /// Edit through comments, then deliver (new mentions only; never a duplicate).
    pub fn edit(&self, id: &str, author: &str, body: &Value) -> Result<()> {
        self.comments.edit(id, author, body)?;
        self.deliver(id).map(|_| ())
    }

    /// Approve through moderation (live RBAC + audit), then deliver.
    pub fn approve(&self, actor: &str, comment: &str, reason: &str) -> Result<()> {
        self.comments.approve(actor, comment, reason)?;
        self.deliver(comment).map(|_| ())
    }
}
