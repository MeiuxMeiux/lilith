//! Cross-device add: a single-use link/QR token, 10 minutes, only its hash stored.

use lilith_store::{Conn, Store, Ulid};
use sha2::{Digest, Sha256};

use super::LINK_TTL_MS;
use super::{in_tx, may_manage, need_step_up, AuditHook, Devices, Error, Event, Result};
use crate::session::Session;

/// A fresh add link. Show `token` once (as a link fragment or QR); `Debug` hides it.
#[derive(Clone)]
pub struct AddLink {
    pub id: Ulid,
    pub token: String,
    pub expires_ms: i64,
}

impl std::fmt::Debug for AddLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddLink")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

pub(super) fn link_hash(token: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(b"lilith-device-link\0");
    h.update(token.as_bytes());
    h.finalize().to_vec()
}

impl Devices {
    /// Mint a single-use add link for `user` (needs step-up; another user's needs
    /// `users.manage`). Valid for 10 minutes; only the hash is stored.
    pub fn create_link(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        s: &Session,
        user: Ulid,
    ) -> Result<AddLink> {
        need_step_up(s)?;
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
        let (id, token, now) = (Ulid::new(), hex::encode(b), self.now());
        let expires_ms = now + LINK_TTL_MS;
        in_tx(store, |c| {
            may_manage(c, s.user, user)?;
            c.execute(
                "INSERT INTO device_add_links (id, user_id, created_by, token_hash,
                 created_ms, expires_ms, created_session) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (id, user, s.user, link_hash(&token), now, expires_ms, s.id),
            )?;
            let ev = Event::LinkCreated {
                actor: s.user,
                user,
                link: id,
                expires_ms,
            };
            Ok(hook.record(c, &ev)?)
        })?;
        Ok(AddLink {
            id,
            token,
            expires_ms,
        })
    }
}

impl Devices {
    /// SEC-A15: refuse ([`Error::LinkRevoked`]) unless link `id`'s minter still may manage
    /// its user (live `users.manage` for another user) and the minting session is live
    /// (not revoked, idle or past its absolute lifetime).
    pub(super) fn minter_live(&self, c: &Conn<'_>, id: Ulid) -> Result<()> {
        let (user, by, sid): (Ulid, Ulid, Option<Ulid>) = c.one(
            "SELECT user_id, created_by, created_session FROM device_add_links WHERE id = ?1",
            [id],
        )?;
        if may_manage(c, by, user).is_err() {
            return Err(Error::LinkRevoked);
        }
        let Some(sid) = sid else {
            return Err(Error::LinkRevoked);
        };
        let row: Option<(i64, i64)> = c.opt(
            "SELECT created_ms, last_seen_ms FROM sessions
             WHERE id = ?1 AND user_id = ?2 AND revoked_ms IS NULL",
            (sid, by),
        )?;
        let (p, now) = (self.sessions.policy(), self.now());
        match row {
            Some((made, seen)) if now < made + p.absolute_ms && now < seen + p.idle_ms => Ok(()),
            _ => Err(Error::LinkRevoked),
        }
    }
}
