//! Casting a ballot: poll open, picks valid, voter admitted, then one transaction that
//! refuses banned members, upserts the single ballot row (a change is an UPDATE, only
//! when the poll allows it) and moves the cached counts by the old/new difference.

use lilith_store::{params, Conn};

use super::{GuestBallot, Poll, PollError, PollResult, Polls, Voters};
use crate::comments::{Error, Result};

/// Newest N7-04 sanction row of `kind` in force at `now` (same rule as moderation).
fn sanctioned(c: &Conn<'_>, member: &str, kind: &str, now: i64) -> Result<bool> {
    let row: Option<(i64, Option<i64>)> = c.opt(
        "SELECT active, expires_at FROM community_sanctions
         WHERE member_id = ?1 AND kind = ?2 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![member, kind],
    )?;
    Ok(matches!(row, Some((1, exp)) if exp.is_none_or(|e| now < e)))
}

/// Add `delta` to one cached count (option -1 = counted ballots).
pub(super) fn bump(c: &Conn<'_>, poll: &str, option: i64, delta: i64) -> Result<()> {
    if delta != 0 {
        c.execute(
            "INSERT INTO community_poll_counts (poll_id, option, n) VALUES (?1, ?2, ?3)
             ON CONFLICT (poll_id, option) DO UPDATE SET n = n + excluded.n",
            params![poll, option, delta],
        )?;
    }
    Ok(())
}

/// Sorted, deduplicated picks, each a valid option, at most `max_picks`.
fn clean(p: &Poll, picks: &[u16]) -> Result<Vec<u16>> {
    let mut v = picks.to_vec();
    v.sort_unstable();
    v.dedup();
    if v.is_empty() || v.len() != picks.len() {
        return Err(Error::Bad("pick each option at most once, at least one"));
    }
    if v.len() > usize::from(p.max_picks) {
        return Err(Error::Bad("too many picks"));
    }
    if v.iter().any(|&i| usize::from(i) >= p.options.len()) {
        return Err(Error::Bad("no such option"));
    }
    Ok(v)
}

impl Polls {
    /// Open poll `id` and the cleaned picks.
    fn open(&self, id: &str, picks: &[u16]) -> PollResult<(Poll, Vec<u16>)> {
        let p = self.get(id)?;
        if p.closed_at(self.now()) {
            return Err(PollError::Closed);
        }
        let v = clean(&p, picks)?;
        Ok((p, v))
    }

    /// Member `member` votes `picks` (option indexes). Returns the stored picks.
    pub fn vote(&self, member: &str, id: &str, picks: &[u16]) -> PollResult<Vec<u16>> {
        let (p, v) = self.open(id, picks)?;
        if member.is_empty() || !(self.comments.ports.is_member)(member) {
            return Err(Error::NotMember.into());
        }
        if !self.members.admit(member) {
            return Err(Error::RateLimited.into());
        }
        Ok(self.store(&p, "member", member, v)?)
    }

    /// A guest votes `picks` on a guest poll, after every guest gate.
    pub fn vote_guest(&self, g: &GuestBallot, id: &str, picks: &[u16]) -> PollResult<Vec<u16>> {
        let (p, v) = self.open(id, picks)?;
        if p.voters != Voters::Guest {
            return Err(Error::NotMember.into());
        }
        self.admit_guest(g)?;
        Ok(self.store(&p, "guest", &g.guest_id, v)?)
    }

    fn store(&self, p: &Poll, kind: &str, voter: &str, picks: Vec<u16>) -> Result<Vec<u16>> {
        let now = self.now();
        let json = serde_json::to_string(&picks).map_err(|_| Error::Bad("picks"))?;
        self.comments.write(|c| {
            let member = kind == "member";
            if member && sanctioned(c, voter, "ban", now)? {
                return Err(Error::Banned);
            }
            let shadow = member && sanctioned(c, voter, "shadow", now)?;
            let old: Option<(String, i64)> = c.opt(
                "SELECT picks, shadow FROM community_poll_ballots
                 WHERE poll_id = ?1 AND voter_kind = ?2 AND voter_id = ?3",
                params![p.id, kind, voter],
            )?;
            let old_picks: Vec<u16> = match &old {
                Some(_) if !p.allow_change => return Err(Error::Duplicate),
                Some((o, 0)) => serde_json::from_str(o).unwrap_or_default(),
                _ => Vec::new(),
            };
            c.execute(
                "INSERT INTO community_poll_ballots (poll_id, voter_kind, voter_id, picks,
                 shadow, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                 ON CONFLICT (poll_id, voter_kind, voter_id) DO UPDATE SET
                 picks = excluded.picks, shadow = excluded.shadow,
                 updated_at = excluded.updated_at",
                params![p.id, kind, voter, json, i64::from(shadow), now],
            )?;
            let new_picks: &[u16] = if shadow { &[] } else { &picks };
            let was = i64::from(!old_picks.is_empty());
            bump(c, &p.id, -1, i64::from(!new_picks.is_empty()) - was)?;
            for i in 0..p.options.len() {
                let has = |v: &[u16]| v.iter().any(|&x| usize::from(x) == i);
                let d = i64::from(has(new_picks)) - i64::from(has(&old_picks));
                bump(c, &p.id, i64::try_from(i).unwrap_or(i64::MAX), d)?;
            }
            Ok(picks)
        })
    }
}
