//! The live sign-up switch, email shape check, and reclaiming stale pending sign-ups.

use lilith_store::{Conn, Store, Ulid};

use super::{in_tx, AuditHook, Error, Event, Members, Result, PENDING_MS, SETTINGS};
use crate::rbac;

/// Whether public sign-up is open right now (read live, never cached).
pub fn signups_open(c: &Conn<'_>) -> Result<bool> {
    let sql = "SELECT signups_open FROM member_settings WHERE id = 1";
    Ok(c.opt::<(bool,)>(sql, [])?.is_some_and(|r| r.0))
}

/// Lowercased, trimmed address with one `@`, a dotted domain, <= 254 chars.
pub(super) fn clean_email(e: &str) -> Result<String> {
    let e = e.trim().to_lowercase();
    let ok = e.len() <= 254
        && !e.chars().any(|c| c.is_whitespace() || c.is_control())
        && matches!(e.split_once('@'), Some((l, d)) if !l.is_empty()
            && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && !d.contains('@'));
    ok.then_some(e).ok_or(Error::BadEmail)
}

/// Free handles held by sign-ups whose ceremony never finished within [`PENDING_MS`].
pub(super) fn reclaim(c: &Conn<'_>, hook: &dyn AuditHook, now: i64) -> Result<usize> {
    let stale: Vec<(Ulid,)> = c.all(
        "SELECT user_id FROM member_profiles WHERE status = 'pending' AND created_ms <= ?1",
        [now - PENDING_MS],
    )?;
    let n = stale.len();
    for (user,) in stale {
        c.execute(
            "UPDATE member_profiles SET status = 'abandoned', handle = NULL, skeleton = NULL,
             email = NULL WHERE user_id = ?1",
            [user],
        )?;
        c.execute(
            "UPDATE users SET deleted_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?1 AND deleted_at IS NULL",
            [user],
        )?;
        hook.record(c, &Event::Abandoned { user })?;
    }
    Ok(n)
}

impl Members {
    /// The pending-sign-up sweeper: free every stale pending sign-up's handle now (start
    /// does this too). Audited per sign-up. Returns how many were freed.
    pub fn sweep_pending(&self, store: &Store, hook: &dyn AuditHook) -> Result<usize> {
        let now = self.now();
        in_tx(store, |c| reclaim(c, hook, now))
    }

    /// Open or close public sign-up. Needs `settings.edit`, checked live.
    pub fn set_signups(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        open: bool,
    ) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            rbac::authorize(c, actor, SETTINGS)?;
            c.execute(
                "UPDATE member_settings SET signups_open = ?1, updated_ms = ?2, updated_by = ?3
                 WHERE id = 1",
                (open, now, actor),
            )?;
            Ok(hook.record(c, &Event::SignupsSet { actor, open })?)
        })
    }
}
