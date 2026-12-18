//! Casting: live member check, per-member rate limit, target and section checks, then
//! one transaction that refuses a self-vote, upserts the member's row and recounts the
//! target's counters from its rows ([`settle`]). Never a second row.

use lilith_store::{params, Conn};

use super::config::{mode_in, reactions_in};
use super::count::settle;
use super::{sanctioned, Mode, Target, Votes};
use crate::comments::{Error, Result};

impl Votes {
    /// Checks shared by votes and reactions; returns the section lineage.
    fn admit(&self, member: &str, t: &Target) -> Result<Vec<String>> {
        if member.is_empty() || !(self.comments.ports.is_member)(member) {
            return Err(Error::NotMember);
        }
        if !self.limiter.admit(member) {
            return Err(Error::RateLimited);
        }
        self.lineage(t)
    }

    /// Ban refusal; returns whether the member is shadow-limited.
    fn sanction(c: &Conn<'_>, member: &str, now: i64) -> Result<bool> {
        if sanctioned(c, member, "ban", now)? {
            return Err(Error::Banned);
        }
        sanctioned(c, member, "shadow", now)
    }

    /// Vote `value` (1 up, -1 down) on `t`. The same value again toggles the vote
    /// off; the opposite value switches it. Returns the member's vote now (-1, 0, 1).
    pub fn vote(&self, member: &str, t: &Target, value: i8) -> Result<i8> {
        if value != 1 && value != -1 {
            return Err(Error::Bad("vote must be 1 or -1"));
        }
        let lineage = self.admit(member, t)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            match mode_in(c, &lineage)? {
                Mode::Off => return Err(Error::Off),
                Mode::Up if value == -1 => return Err(Error::Bad("downvotes are off here")),
                _ => {}
            }
            if let Target::Comment(id) = t {
                let (author,): (String,) = c.one(
                    "SELECT author_id FROM community_comments WHERE id = ?1",
                    params![id],
                )?;
                if author == member {
                    return Err(Error::Bad("no self-votes"));
                }
            }
            let shadow = Self::sanction(c, member, now)?;
            let old: Option<(i64,)> = c.opt(
                "SELECT value FROM community_votes
                 WHERE target_kind = ?1 AND target_id = ?2 AND member_id = ?3",
                params![t.kind(), t.id(), member],
            )?;
            let ov = old.map_or(0, |(v,)| v);
            let v = i64::from(value);
            let nv = if ov == v { 0 } else { v };
            c.execute(
                "INSERT INTO community_votes (target_kind, target_id, member_id, value,
                 shadow, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                 ON CONFLICT (target_kind, target_id, member_id) DO UPDATE SET
                 value = excluded.value, shadow = excluded.shadow,
                 updated_at = excluded.updated_at",
                params![t.kind(), t.id(), member, nv, i64::from(shadow), now],
            )?;
            settle(c, t, &["up", "down"])?;
            Ok(if nv == 0 { 0 } else { value })
        })
    }

    /// Toggle reaction `code` on `t` (one of each per member). Returns whether it is
    /// on now. Refused when the section does not enable `code`.
    pub fn react(&self, member: &str, t: &Target, code: &str) -> Result<bool> {
        let lineage = self.admit(member, t)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            let allowed = reactions_in(c, &lineage)?;
            if allowed.is_empty() {
                return Err(Error::Off);
            }
            if !allowed.iter().any(|a| a == code) {
                return Err(Error::Bad("reaction not allowed here"));
            }
            let shadow = Self::sanction(c, member, now)?;
            let old: Option<(i64,)> = c.opt(
                "SELECT active FROM community_reactions WHERE target_kind = ?1
                 AND target_id = ?2 AND member_id = ?3 AND code = ?4",
                params![t.kind(), t.id(), member, code],
            )?;
            let oa = old.map_or(0, |(a,)| a);
            let na = 1 - oa;
            c.execute(
                "INSERT INTO community_reactions (target_kind, target_id, member_id, code,
                 active, shadow, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (target_kind, target_id, member_id, code) DO UPDATE SET
                 active = excluded.active, shadow = excluded.shadow,
                 updated_at = excluded.updated_at",
                params![t.kind(), t.id(), member, code, na, i64::from(shadow), now],
            )?;
            settle(c, t, &[&format!("r:{code}")])?;
            Ok(na == 1)
        })
    }
}
