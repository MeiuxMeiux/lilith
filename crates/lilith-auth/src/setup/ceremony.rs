//! Shared pieces: the rollback transaction, burning a token, and finishing a
//! registration started by a setup link or an invite.

use lilith_store::{Conn, Store, Ulid};

use super::{AuditHook, Error, Event, Kind, Result, Setup};
use crate::webauthn::RegisterPublicKeyCredential;

fn table(kind: Kind) -> &'static str {
    match kind {
        Kind::Setup | Kind::Recovery => "setup_links",
        Kind::Invite => "invites",
    }
}

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub(super) fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("setup refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// Mark a burned token's row: `used_ms` set, and the burn audited with the refusal.
pub(super) fn burn(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    kind: Kind,
    id: Ulid,
    now: i64,
    refused: Option<&Error>,
) -> Result<()> {
    let sql = format!("UPDATE {} SET used_ms = ?2 WHERE id = ?1", table(kind));
    c.execute(&sql, (id, now))?;
    let ev = Event::Redeemed {
        kind,
        id,
        user: None,
        refused: refused.map(ToString::to_string),
    };
    Ok(hook.record(c, &ev)?)
}

impl Setup {
    /// Start the passkey registration for `user` and pin its challenge to row `id`; the
    /// passkey's `established_by` is the link or invite id.
    pub(super) fn start_for(
        &self,
        store: &Store,
        kind: Kind,
        id: Ulid,
        user: Ulid,
    ) -> Result<(Ulid, crate::webauthn::CreationChallengeResponse)> {
        let by = id.to_string();
        let (challenge, ccr) = self
            .passkeys
            .start_registration_by(store, user, Some(&by))?;
        let sql = format!("UPDATE {} SET challenge_id = ?2 WHERE id = ?1", table(kind));
        store.write(|c| c.execute(&sql, (id, challenge)))?;
        Ok((challenge, ccr))
    }

    /// Finish a registration started by a link or invite of `kind`: store the passkey,
    /// mark the row done and audit. If the audit fails the passkey is revoked again.
    pub(super) fn finish_for(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        kind: Kind,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<(Ulid, Ulid)> {
        let sql = format!(
            "SELECT id, user_id FROM {} WHERE challenge_id = ?1 AND done_ms IS NULL",
            table(kind)
        );
        let row: Option<(Ulid, Ulid)> = store.read(|c| c.opt(&sql, [challenge]))?;
        let (id, user) = row.ok_or(Error::NotYourCeremony)?;
        if kind == Kind::Setup && super::first::has_passkey(store, user)? {
            return Err(Error::OwnerExists);
        }
        let passkey = self
            .passkeys
            .finish_registration(store, challenge, resp, label)?;
        let done = format!("UPDATE {} SET done_ms = ?2 WHERE id = ?1", table(kind));
        let now = self.now();
        let ev = Event::Completed {
            kind,
            id,
            user,
            passkey,
        };
        let out = in_tx(store, |c| {
            c.execute(&done, (id, now))?;
            Ok(hook.record(c, &ev)?)
        });
        if let Err(e) = out {
            store.write(|c| {
                c.execute(
                    "UPDATE passkeys SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                     WHERE id = ?1",
                    [passkey],
                )
            })?;
            return Err(e);
        }
        Ok((user, passkey))
    }
}

impl Setup {
    /// Finish the invited user's passkey registration; returns `(user, passkey)`. An owner
    /// invite's user becomes owner only here (`owner_invite.rs`).
    pub fn finish_invite(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<(Ulid, Ulid)> {
        let (user, passkey) = self.finish_for(store, hook, Kind::Invite, challenge, resp, label)?;
        self.promote_owner(store, hook, user)?;
        Ok((user, passkey))
    }
}
