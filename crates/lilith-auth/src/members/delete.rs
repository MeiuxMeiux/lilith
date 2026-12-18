//! Account deletion: soft first (sessions killed), then an idempotent scrub job that
//! UPDATEs the PII away and keeps the rows. Never a DELETE.

use lilith_store::{Store, Ulid};

use super::profile::may_edit;
use super::{in_tx, AuditHook, Error, Event, Members, Result};
use super::{DELETED_NAME, MEMBER, SCRUB_JOB};
use crate::session::Session;

/// Hand this to the K1-04 queue: `queue.enqueue(kind, &payload, Some(&idem_key), n)`.
/// The idempotency key is the user id, so a repeat delete enqueues nothing new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubJob {
    pub kind: &'static str,
    pub payload: String,
    pub idem_key: String,
}

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";

impl Members {
    /// Soft-delete member `user` (the member themself or a `users.manage` holder; both
    /// need a fresh step-up). Kills every session at once. Returns the scrub job.
    pub fn delete(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: &Session,
        user: Ulid,
    ) -> Result<ScrubJob> {
        if !actor.stepped_up() {
            return Err(Error::StepUp);
        }
        let now = self.now();
        in_tx(store, |c| {
            may_edit(c, actor.user, user)?;
            let row: Option<(String, String)> = c.opt(
                "SELECT u.role, p.status FROM users u JOIN member_profiles p ON p.user_id = u.id
                 WHERE u.id = ?1 AND u.deleted_at IS NULL",
                [user],
            )?;
            match row {
                None => return Err(Error::Unknown),
                Some((role, _)) if role != MEMBER => return Err(Error::NotMember),
                Some((_, s)) if s != "active" && s != "pending" => return Err(Error::Unknown),
                Some(_) => {}
            }
            c.execute(
                "UPDATE member_profiles SET status = 'deleted', deleted_ms = ?2 WHERE user_id = ?1",
                (user, now),
            )?;
            c.execute(
                &format!("UPDATE users SET deleted_at = {NOW} WHERE id = ?1"),
                [user],
            )?;
            let sessions = c.execute(
                "UPDATE sessions SET revoked_ms = ?2, revoked_by = ?3
                 WHERE user_id = ?1 AND revoked_ms IS NULL",
                (user, now, actor.user),
            )?;
            let ev = Event::Deleted {
                actor: actor.user,
                user,
                sessions,
            };
            Ok(hook.record(c, &ev)?)
        })?;
        Ok(ScrubJob {
            kind: SCRUB_JOB,
            payload: user.to_string(),
            idem_key: user.to_string(),
        })
    }

    /// Scrub deleted member `user`: email, handle, bio, avatar to NULL; display name to
    /// [`DELETED_NAME`]; passkeys revoked with credential, id and label blanked; session
    /// labels and challenge state blanked. `Ok(false)` if already scrubbed (idempotent).
    pub fn scrub(&self, store: &Store, hook: &dyn AuditHook, user: Ulid) -> Result<bool> {
        let now = self.now();
        in_tx(store, |c| {
            let st: Option<(String,)> = c.opt(
                "SELECT status FROM member_profiles WHERE user_id = ?1",
                [user],
            )?;
            match st.as_ref().map(|s| s.0.as_str()) {
                None => return Err(Error::Unknown),
                Some("scrubbed") => return Ok(false),
                Some("deleted") => {}
                Some(_) => return Err(Error::NotDeleted),
            }
            c.execute(
                "UPDATE member_profiles SET handle = NULL, skeleton = NULL, email = NULL,
                 bio = NULL, avatar_key = NULL, status = 'scrubbed', scrubbed_ms = ?2
                 WHERE user_id = ?1",
                (user, now),
            )?;
            let sql =
                format!("UPDATE users SET display_name = ?2, updated_at = {NOW} WHERE id = ?1");
            c.execute(&sql, (user, DELETED_NAME))?;
            let sql = format!(
                "UPDATE passkeys SET revoked_at = COALESCE(revoked_at, {NOW}), label = 'removed',
                 credential = '{{}}', credential_id = CAST(id AS BLOB), last_used_at = NULL
                 WHERE user_id = ?1"
            );
            let passkeys = c.execute(&sql, [user])?;
            c.execute(
                "UPDATE sessions SET label = 'removed', revoked_ms = COALESCE(revoked_ms, ?2)
                 WHERE user_id = ?1",
                (user, now),
            )?;
            c.execute(
                "UPDATE webauthn_challenges SET state = '{}',
                 consumed_ms = COALESCE(consumed_ms, ?2) WHERE user_id = ?1",
                (user, now),
            )?;
            hook.record(c, &Event::Scrubbed { user, passkeys })?;
            Ok(true)
        })
    }

    /// The K1-04 handler body for [`SCRUB_JOB`]: the payload is the user id.
    pub fn run_scrub_job(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        payload: &str,
    ) -> std::result::Result<(), String> {
        let user: Ulid = payload
            .parse()
            .map_err(|_| "bad scrub payload".to_string())?;
        self.scrub(store, hook, user)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Deleted members not yet scrubbed, for a sweeper to re-enqueue after a crash.
    pub fn pending_scrubs(&self, store: &Store) -> Result<Vec<Ulid>> {
        let rows: Vec<(Ulid,)> = store.read(|c| {
            c.all(
                "SELECT user_id FROM member_profiles WHERE status = 'deleted' ORDER BY deleted_ms",
                [],
            )
        })?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
}
