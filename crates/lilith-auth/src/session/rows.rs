//! Row lookups shared by the session ops.

use lilith_store::{Conn, Ulid};

use super::token::{hash, well_formed};
use super::Result;

/// A live session row.
pub(super) struct Live {
    pub id: Ulid,
    pub user: Ulid,
    pub privilege: String,
    pub created: i64,
    pub seen: i64,
    pub step_up: Option<i64>,
    /// Matched the token a rotation just replaced, inside its grace window (SEC-A12).
    pub grace: bool,
}

/// The live session for `token`: its current token, or the one it just rotated away
/// from while `now` is still inside that token's grace window.
pub(super) fn live_by_token(c: &Conn<'_>, token: &str, now: i64) -> Result<Option<Live>> {
    if !well_formed(token) {
        return Ok(None);
    }
    let h = hash(token);
    let head: Option<(Ulid, Ulid, String, i64)> = c.opt(
        "SELECT id, user_id, privilege, created_ms FROM sessions
         WHERE (token_hash = ?1 OR (prev_token_hash = ?1 AND prev_until_ms > ?2))
           AND revoked_ms IS NULL",
        (&h, now),
    )?;
    let Some((id, user, privilege, created)) = head else {
        return Ok(None);
    };
    let (seen, step_up, prev): (i64, Option<i64>, i64) = c.one(
        "SELECT last_seen_ms, step_up_ms, token_hash IS NOT ?2 FROM sessions WHERE id = ?1",
        (id, &h),
    )?;
    Ok(Some(Live {
        id,
        user,
        privilege,
        created,
        seen,
        step_up,
        grace: prev != 0,
    }))
}
