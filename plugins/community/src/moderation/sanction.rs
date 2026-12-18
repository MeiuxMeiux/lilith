//! Bans and shadow limits: append-only rows, the newest per (member, kind) decides.
//! An imposed sanction is in force while `now < expires_at` (or forever when NULL), so
//! expiry lifts at the boundary with no sweeper; a manual lift is a new row.

use lilith_store::{params, Conn, Ulid};
use serde_json::json;

use super::reason_ok;
use crate::comments::{Comments, Error, Result};

/// The two sanction kinds (column `kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Ban,
    Shadow,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ban => "ban",
            Self::Shadow => "shadow",
        }
    }
}

/// Is `member` under `kind` at `now`?
pub(super) fn in_force(c: &Conn<'_>, member: &str, kind: Kind, now: i64) -> Result<bool> {
    let row: Option<(i64, Option<i64>)> = c.opt(
        "SELECT active, expires_at FROM community_sanctions
         WHERE member_id = ?1 AND kind = ?2 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![member, kind.as_str()],
    )?;
    Ok(matches!(row, Some((1, exp)) if exp.is_none_or(|e| now < e)))
}

/// One sanction row as imposed (`active`) or lifted.
struct Row<'a> {
    member: &'a str,
    kind: Kind,
    active: bool,
    expires_at: Option<i64>,
    actor: &'a str,
    reason: &'a str,
    now: i64,
}

fn insert(c: &Conn<'_>, r: &Row<'_>) -> Result<()> {
    c.execute(
        "INSERT INTO community_sanctions
         (id, member_id, kind, active, expires_at, actor_id, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            Ulid::new().to_string(),
            r.member,
            r.kind.as_str(),
            i64::from(r.active),
            r.expires_at,
            r.actor,
            r.reason,
            r.now
        ],
    )?;
    Ok(())
}

impl Comments {
    /// Ban `member` from posting until `until` (ms; `None` = until unbanned).
    pub fn ban(&self, actor: &str, member: &str, reason: &str, until: Option<i64>) -> Result<()> {
        self.sanction(actor, member, reason, Kind::Ban, Some(until))
    }

    /// Lift a ban (a new row; the ban stays in history).
    pub fn unban(&self, actor: &str, member: &str, reason: &str) -> Result<()> {
        self.sanction(actor, member, reason, Kind::Ban, None)
    }

    /// Shadow-limit `member` until `until`: their new posts reach only them and
    /// moderators, at a reduced rate.
    pub fn shadow_limit(
        &self,
        actor: &str,
        member: &str,
        reason: &str,
        until: Option<i64>,
    ) -> Result<()> {
        self.sanction(actor, member, reason, Kind::Shadow, Some(until))
    }

    /// Lift a shadow limit (a new row). Posts made while limited stay shadowed.
    pub fn unshadow(&self, actor: &str, member: &str, reason: &str) -> Result<()> {
        self.sanction(actor, member, reason, Kind::Shadow, None)
    }

    /// `impose` = Some(expiry) to impose, None to lift.
    fn sanction(
        &self,
        actor: &str,
        member: &str,
        reason: &str,
        kind: Kind,
        impose: Option<Option<i64>>,
    ) -> Result<()> {
        let m = self.moderator(actor)?;
        let reason = reason_ok(reason)?;
        if member.is_empty() || member == actor || self.can_moderate(member) {
            return Err(Error::Forbidden);
        }
        let now = self.now();
        let expires_at = impose.flatten();
        if expires_at.is_some_and(|e| e <= now) {
            return Err(Error::Bad("expiry must be in the future"));
        }
        let action = match (kind, impose.is_some()) {
            (Kind::Ban, true) => "community.ban",
            (Kind::Ban, false) => "community.unban",
            (Kind::Shadow, true) => "community.shadow",
            (Kind::Shadow, false) => "community.unshadow",
        };
        let data = json!({ "reason": reason, "expires_at": expires_at });
        self.record(m, actor, action, &format!("member:{member}"), data)?;
        let row = Row {
            member,
            kind,
            active: impose.is_some(),
            expires_at,
            actor,
            reason,
            now,
        };
        self.write(|c| insert(c, &row))
    }
}
