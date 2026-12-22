//! List, label and remove devices; issue sessions linked to the passkey that signed in.

use lilith_store::{Conn, Store, Ulid};

use super::{in_tx, may_manage, need_step_up, AuditHook, Devices, Error, Event, Result};
use crate::session::Session;

/// One device (live passkey) as shown on the devices screen. Holds no key material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: Ulid,
    pub label: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    /// Session id, setup token id or `recovery:<set id>`; `None` for legacy passkeys.
    pub established_by: Option<String>,
}

/// Trimmed label: 1 to 64 characters, no control characters.
pub(super) fn clean_label(label: &str) -> Result<&str> {
    let l = label.trim();
    let n = l.chars().count();
    if n == 0 || n > 64 || l.chars().any(char::is_control) {
        return Err(Error::BadLabel);
    }
    Ok(l)
}

/// The owner of passkey `id` while it is live.
pub(crate) fn live_owner(c: &Conn<'_>, id: Ulid) -> lilith_store::Result<Option<Ulid>> {
    let q = "SELECT user_id FROM passkeys WHERE id = ?1 AND revoked_at IS NULL";
    Ok(c.opt::<(Ulid,)>(q, [id])?.map(|r| r.0))
}

/// [`live_owner`], refusing an unknown or removed passkey.
pub(super) fn owner_of(c: &Conn<'_>, id: Ulid) -> Result<Ulid> {
    live_owner(c, id)?.ok_or(Error::UnknownDevice(id))
}

impl Devices {
    /// Live devices of `user`, oldest first.
    pub fn list(&self, store: &Store, actor: Ulid, user: Ulid) -> Result<Vec<DeviceInfo>> {
        store.read(|c| Ok(may_manage(c, actor, user)))??;
        type Row = (Ulid, String, String, Option<String>);
        let live =
            "FROM passkeys WHERE user_id = ?1 AND revoked_at IS NULL ORDER BY created_at, id";
        let (rows, by): (Vec<Row>, Vec<(Option<String>,)>) = store.read(|c| {
            let rows = c.all(
                &format!("SELECT id, label, created_at, last_used_at {live}"),
                [user],
            )?;
            Ok((
                rows,
                c.all(&format!("SELECT established_by {live}"), [user])?,
            ))
        })?;
        let info =
            |((id, label, created_at, last_used_at), (established_by,)): (Row, _)| DeviceInfo {
                id,
                label,
                created_at,
                last_used_at,
                established_by,
            };
        Ok(rows.into_iter().zip(by).map(info).collect())
    }

    /// Rename device `id`. Audited with the old and new label.
    pub fn label(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        id: Ulid,
        label: &str,
    ) -> Result<()> {
        let to = clean_label(label)?.to_owned();
        in_tx(store, |c| {
            may_manage(c, actor, owner_of(c, id)?)?;
            let (from,): (String,) = c.one("SELECT label FROM passkeys WHERE id = ?1", [id])?;
            c.execute("UPDATE passkeys SET label = ?2 WHERE id = ?1", (id, &to))?;
            hook.record(
                c,
                &Event::Labeled {
                    actor,
                    device: id,
                    from,
                    to: to.clone(),
                },
            )?;
            Ok(())
        })
    }

    /// Remove device `id` (needs step-up). Refuses the user's last live passkey; kills
    /// every session the passkey started in the same transaction. Returns how many.
    pub fn remove(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: &Session,
        id: Ulid,
    ) -> Result<usize> {
        need_step_up(actor)?;
        let now = self.now();
        in_tx(store, |c| {
            let user = owner_of(c, id)?;
            may_manage(c, actor.user, user)?;
            let (live,): (i64,) = c.one(
                "SELECT COUNT(*) FROM passkeys WHERE user_id = ?1 AND revoked_at IS NULL",
                [user],
            )?;
            if live <= 1 {
                return Err(Error::LastPasskey);
            }
            c.execute(
                "UPDATE passkeys SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1",
                [id],
            )?;
            let sessions = c.execute(
                "UPDATE sessions SET revoked_ms = ?2, revoked_by = ?3
                 WHERE revoked_ms IS NULL
                   AND id IN (SELECT session_id FROM device_sessions WHERE passkey_id = ?1)",
                (id, now, actor.user),
            )?;
            let ev = Event::Removed {
                actor: actor.user,
                user,
                device: id,
                sessions,
            };
            hook.record(c, &ev)?;
            Ok(sessions)
        })
    }
}
