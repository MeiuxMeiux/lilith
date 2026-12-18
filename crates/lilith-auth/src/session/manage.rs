//! Session list and revoke. Revoke is immediate: the next request with that token 401s.
//!
//! Who may act: the session's own user, or an actor holding `users.manage` (checked
//! live). Only an owner may list or revoke another owner's sessions.

use lilith_store::{Conn, Store, Ulid};

use super::{in_tx, Error, Result, Sessions};
use crate::rbac;

/// One session as shown on the devices screen. Holds no token material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: Ulid,
    pub label: String,
    pub created_ms: i64,
    pub last_seen_ms: i64,
}

/// Refuse unless `actor` may manage `user`'s sessions.
fn may_manage(c: &Conn<'_>, actor: Ulid, user: Ulid) -> Result<()> {
    if actor == user {
        return Ok(());
    }
    rbac::authorize(c, actor, "users.manage")?;
    let target = rbac::role_of(c, user)?;
    if target == rbac::OWNER && rbac::role_of(c, actor)? != rbac::OWNER {
        return Err(Error::Forbidden(
            "only an owner manages an owner's sessions",
        ));
    }
    Ok(())
}

impl Sessions {
    /// Live (not revoked, not expired) sessions of `user`, newest first.
    pub fn list(&self, store: &Store, actor: Ulid, user: Ulid) -> Result<Vec<SessionInfo>> {
        let now = self.now();
        let p = self.policy;
        store.read(|c| Ok(may_manage(c, actor, user)))??;
        let rows: Vec<(Ulid, String, i64, i64)> = store.read(|c| {
            c.all(
                "SELECT id, label, created_ms, last_seen_ms FROM sessions
                 WHERE user_id = ?1 AND revoked_ms IS NULL
                   AND created_ms > ?2 AND last_seen_ms > ?3
                 ORDER BY created_ms DESC, id DESC",
                (user, now - p.absolute_ms, now - p.idle_ms),
            )
        })?;
        Ok(rows
            .into_iter()
            .map(|(id, label, created_ms, last_seen_ms)| SessionInfo {
                id,
                label,
                created_ms,
                last_seen_ms,
            })
            .collect())
    }

    /// Revoke session `id`. Already-revoked sessions stay revoked (no-op).
    pub fn revoke(&self, store: &Store, actor: Ulid, id: Ulid) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            let (user,): (Ulid,) = c
                .opt("SELECT user_id FROM sessions WHERE id = ?1", [id])?
                .ok_or(Error::UnknownSession(id))?;
            may_manage(c, actor, user)?;
            c.execute(
                "UPDATE sessions SET revoked_ms = ?2, revoked_by = ?3
                 WHERE id = ?1 AND revoked_ms IS NULL",
                (id, now, actor),
            )?;
            Ok(())
        })
    }

    /// Revoke every live session of `user` except `keep` (e.g. the caller's own).
    /// Returns how many were revoked.
    pub fn revoke_all(
        &self,
        store: &Store,
        actor: Ulid,
        user: Ulid,
        keep: Option<Ulid>,
    ) -> Result<usize> {
        let now = self.now();
        in_tx(store, |c| {
            may_manage(c, actor, user)?;
            Ok(c.execute(
                "UPDATE sessions SET revoked_ms = ?2, revoked_by = ?3
                 WHERE user_id = ?1 AND revoked_ms IS NULL AND id IS NOT ?4",
                (user, now, actor, keep),
            )?)
        })
    }
}
