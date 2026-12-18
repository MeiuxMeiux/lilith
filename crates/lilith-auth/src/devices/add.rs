//! Adding a device on the signed-in device (needs step-up).

use lilith_store::{Store, Ulid};

use super::ops::clean_label;
use super::{in_tx, need_step_up, AuditHook, Devices, Error, Event, Result};
use crate::session::Session;
use crate::webauthn::{CreationChallengeResponse, RegisterPublicKeyCredential};

/// Audit an add; if the audit write fails, revoke the passkey so nothing unaudited lives.
pub(super) fn audit_add(store: &Store, hook: &dyn AuditHook, ev: Event) -> Result<()> {
    let Event::Added { device, .. } = ev else {
        unreachable!("audit_add takes Added")
    };
    if let Err(e) = in_tx(store, |c| Ok(hook.record(c, &ev)?)) {
        store.write(|c| {
            c.execute(
                "UPDATE passkeys SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1",
                [device],
            )
        })?;
        return Err(e);
    }
    Ok(())
}

impl Devices {
    /// Start adding a passkey on this device (needs step-up).
    pub fn start_add(
        &self,
        store: &Store,
        s: &Session,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        need_step_up(s)?;
        let by = s.id.to_string();
        Ok(self
            .passkeys
            .start_registration_by(store, s.user, Some(&by))?)
    }

    /// Finish a same-device add (step-up still fresh, challenge issued for this user).
    pub fn finish_add(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        s: &Session,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<Ulid> {
        need_step_up(s)?;
        let label = clean_label(label)?;
        let owner: Option<(Option<Ulid>,)> = store.read(|c| {
            c.opt(
                "SELECT user_id FROM webauthn_challenges WHERE id = ?1 AND kind = 'register'
                 AND NOT EXISTS (SELECT 1 FROM device_add_links WHERE challenge_id = ?1)",
                [challenge],
            )
        })?;
        if owner != Some((Some(s.user),)) {
            return Err(Error::NotYourCeremony);
        }
        let device = self
            .passkeys
            .finish_registration(store, challenge, resp, label)?;
        let ev = Event::Added {
            actor: s.user,
            user: s.user,
            device,
            via_link: false,
        };
        audit_add(store, hook, ev)?;
        Ok(device)
    }
}
