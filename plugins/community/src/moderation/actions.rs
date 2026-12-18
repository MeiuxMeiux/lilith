//! Moderator actions. Each one: live permission check, input check, one audit event
//! (actor, action, target, reason) appended to the kernel chain, then the change.
//! An audit refusal stops the action, so nothing changes unaudited.

use lilith_store::params;
use serde_json::json;

use super::{reason_ok, AuditEvent, ModState};
use crate::comments::{Comments, Error, Result};

impl Comments {
    /// Approve a comment: visible again (un-held, un-hidden); its open flags resolve.
    pub fn approve(&self, actor: &str, comment: &str, reason: &str) -> Result<()> {
        self.on_comment(actor, comment, reason, "community.approve", "visible", None)
    }

    /// Hide a comment (status change, body kept for moderators); open flags resolve.
    pub fn hide(&self, actor: &str, comment: &str, reason: &str) -> Result<()> {
        let now = self.now();
        let status = self.read(|c| {
            let s: Option<(String,)> = c.opt(
                "SELECT status FROM community_comments WHERE id = ?1",
                params![comment],
            )?;
            Ok(s.map_or_else(|| "visible".into(), |(s,)| s))
        })?;
        let status = if status == "held" { "held" } else { "visible" };
        self.on_comment(actor, comment, reason, "community.hide", status, Some(now))
    }

    fn on_comment(
        &self,
        actor: &str,
        comment: &str,
        reason: &str,
        action: &str,
        status: &str,
        hidden_at: Option<i64>,
    ) -> Result<()> {
        let m = self.moderator(actor)?;
        let reason = reason_ok(reason)?;
        let now = self.now();
        let found: Option<(Option<i64>,)> = self.read(|c| {
            Ok(c.opt(
                "SELECT deleted_at FROM community_comments WHERE id = ?1",
                params![comment],
            )?)
        })?;
        match found {
            None => return Err(Error::NoComment(comment.into())),
            Some((Some(_),)) => return Err(Error::Deleted),
            Some((None,)) => {}
        }
        let target = format!("comment:{comment}");
        self.record(m, actor, action, &target, json!({ "reason": reason }))?;
        self.write(|c| {
            c.execute(
                "UPDATE community_comments SET status = ?2, hidden_at = ?3 WHERE id = ?1",
                params![comment, status, hidden_at],
            )?;
            c.execute(
                "UPDATE community_flags SET resolved_at = ?2
                 WHERE comment_id = ?1 AND resolved_at IS NULL",
                params![comment, now],
            )?;
            Ok(())
        })
    }

    pub(super) fn record(
        &self,
        m: &ModState,
        actor: &str,
        action: &str,
        target: &str,
        data: serde_json::Value,
    ) -> Result<()> {
        let data = data.to_string();
        self.audit(
            m,
            AuditEvent {
                actor,
                action,
                target,
                data: &data,
            },
        )
    }
}
