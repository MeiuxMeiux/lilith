//! Redeeming an add link: a redeem reserves it, only a successful finish spends it.
//!
//! The reservation (`claimed_ms` + the bound `challenge_id`) lasts one challenge TTL; a
//! failed finish releases it at once, an abandoned one when the TTL runs out. A second
//! redeem while reserved is refused ([`Error::LinkBusy`]); an expired link never redeems.

use lilith_store::{Store, Ulid};

use super::add::audit_add;
use super::link::link_hash;
use super::ops::clean_label;
use super::{in_tx, AuditHook, Devices, Error, Event, Result};
use crate::webauthn::{CreationChallengeResponse, RegisterPublicKeyCredential, CHALLENGE_TTL_MS};

impl Devices {
    /// The same service on another relying party (HEARTH-01: a link opened on an added origin).
    pub fn on(&self, passkeys: crate::webauthn::Passkeys) -> Self {
        let mut d = self.clone();
        d.passkeys = passkeys;
        d
    }

    /// Redeem a link on the new device: reserve it and start the registration.
    pub fn redeem_link(
        &self,
        store: &Store,
        token: &str,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        let now = self.now();
        let (link, user, old, by) = in_tx(store, |c| {
            let row: Option<(Ulid, Ulid, i64, Option<i64>)> = c.opt(
                "SELECT id, user_id, expires_ms, used_ms FROM device_add_links
                 WHERE token_hash = ?1",
                [link_hash(token)],
            )?;
            let (id, user, expires, used) = row.ok_or(Error::LinkUnknown)?;
            let (claimed, old, by): (Option<i64>, Option<Ulid>, Option<String>) = c.one(
                "SELECT claimed_ms, challenge_id, created_session FROM device_add_links
                 WHERE id = ?1",
                [id],
            )?;
            if used.is_some() {
                return Err(Error::LinkUsed);
            }
            if now >= expires {
                return Err(Error::LinkExpired);
            }
            if claimed.is_some_and(|t| now < t + CHALLENGE_TTL_MS) {
                return Err(Error::LinkBusy);
            }
            self.minter_live(c, id)?;
            c.execute(
                "UPDATE device_add_links SET claimed_ms = ?2 WHERE id = ?1",
                (id, now),
            )?;
            Ok((id, user, old, by))
        })?;
        let started = self
            .passkeys
            .start_registration_by(store, user, by.as_deref());
        let (challenge, ccr) = match started {
            Ok(v) => v,
            Err(e) => {
                release(store, link, None)?;
                return Err(e.into());
            }
        };
        store.write(|c| {
            // A stale ceremony's challenge is burned, so it can never finish anywhere.
            c.execute(
                "UPDATE webauthn_challenges SET consumed_ms = ?2, state = ''
                 WHERE id = ?1 AND consumed_ms IS NULL",
                (old, now),
            )?;
            c.execute(
                "UPDATE device_add_links SET challenge_id = ?2 WHERE id = ?1",
                (link, challenge),
            )
        })?;
        Ok((challenge, ccr))
    }

    /// Finish a cross-device add started by [`Devices::redeem_link`]; spends the link.
    pub fn finish_link(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<Ulid> {
        let label = clean_label(label)?;
        let row: Option<(Ulid, Ulid, Ulid)> = store.read(|c| {
            c.opt(
                "SELECT id, user_id, created_by FROM device_add_links
                 WHERE challenge_id = ?1 AND used_ms IS NULL",
                [challenge],
            )
        })?;
        let (link, user, actor) = row.ok_or(Error::NotYourCeremony)?;
        if let Err(e) = store.read(|c| Ok(self.minter_live(c, link)))? {
            release(store, link, Some(challenge))?;
            return Err(e);
        }
        let device = match self
            .passkeys
            .finish_registration(store, challenge, resp, label)
        {
            Ok(d) => d,
            Err(e) => {
                release(store, link, Some(challenge))?;
                return Err(e.into());
            }
        };
        let now = self.now();
        store.write(|c| {
            c.execute(
                "UPDATE device_add_links SET used_ms = ?2 WHERE id = ?1 AND used_ms IS NULL",
                (link, now),
            )
        })?;
        let ev = Event::Added {
            actor,
            user,
            device,
            via_link: true,
        };
        audit_add(store, hook, ev)?;
        Ok(device)
    }
}

/// Drop a reservation (only the one bound to `challenge`, when given).
fn release(store: &Store, link: Ulid, challenge: Option<Ulid>) -> Result<()> {
    store.write(|c| {
        c.execute(
            "UPDATE device_add_links SET claimed_ms = NULL WHERE id = ?1 AND used_ms IS NULL
             AND (?2 IS NULL OR challenge_id = ?2)",
            (link, challenge),
        )
    })?;
    Ok(())
}
