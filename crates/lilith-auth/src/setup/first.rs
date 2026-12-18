//! First-boot setup: a single-use, 30-minute link that registers the first owner.

use lilith_store::{Conn, Store, Ulid};

use super::ceremony::{burn, in_tx};
use super::token::{token, token_hash};
use super::SETUP_TTL_MS;
use super::{clean_name, AuditHook, Error, Event, Kind, Minted, RbacBridge, Result, Setup};
use crate::rbac;
use crate::webauthn::{CreationChallengeResponse, RegisterPublicKeyCredential};

/// Whether `user` holds a live passkey.
pub(super) fn has_passkey(store: &Store, user: Ulid) -> Result<bool> {
    Ok(store.read(|c| live_passkey(c, user))?)
}

fn live_passkey(c: &Conn<'_>, user: Ulid) -> lilith_store::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM passkeys WHERE user_id = ?1 AND revoked_at IS NULL)";
    Ok(c.one::<(bool,)>(sql, [user])?.0)
}

/// Who a setup link may register now: `None` creates the first owner, `Some(u)` resumes
/// the owner of an unfinished setup (the only user, an owner made by a setup link, with
/// no live passkey). Anything else is [`Error::OwnerExists`].
pub(super) fn target(c: &Conn<'_>) -> Result<Option<Ulid>> {
    let users: Vec<(Ulid, String, Option<String>)> =
        c.all("SELECT id, role, deleted_at FROM users LIMIT 2", [])?;
    match users.as_slice() {
        [] => Ok(None),
        [(id, role, None)] if role == rbac::OWNER && !live_passkey(c, *id)? => {
            let sql =
                "SELECT EXISTS (SELECT 1 FROM setup_links WHERE user_id = ?1 AND recovery = 0)";
            if c.one::<(bool,)>(sql, [*id])?.0 {
                Ok(Some(*id))
            } else {
                Err(Error::OwnerExists)
            }
        }
        _ => Err(Error::OwnerExists),
    }
}

impl Setup {
    /// Whether this install still needs first-boot setup (no finished owner).
    pub fn needs_setup(&self, store: &Store) -> Result<bool> {
        match store.read(|c| Ok(target(c)))? {
            Ok(_) => Ok(true),
            Err(Error::OwnerExists) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Mint the setup link on an install that needs setup; earlier unused links are
    /// superseded (marked used). Return the token to print once; never log it.
    pub fn mint_setup(&self, store: &Store, hook: &dyn AuditHook) -> Result<Minted> {
        let (id, token, now) = (Ulid::new(), token()?, self.now());
        let expires_ms = now + SETUP_TTL_MS;
        in_tx(store, |c| {
            target(c)?;
            c.execute(
                "UPDATE setup_links SET used_ms = ?1 WHERE used_ms IS NULL",
                [now],
            )?;
            c.execute(
                "INSERT INTO setup_links (id, token_hash, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (id, token_hash(Kind::Setup, &token), now, expires_ms),
            )?;
            let ev = Event::Minted {
                kind: Kind::Setup,
                actor: None,
                id,
                role: rbac::OWNER.into(),
                expires_ms,
            };
            Ok(hook.record(c, &ev)?)
        })?;
        Ok(Minted {
            id,
            token,
            expires_ms,
        })
    }

    /// Redeem the setup link: burns it (committed even when refused), creates the
    /// first owner named `name` (or resumes an unfinished one) and starts registration.
    pub fn redeem_setup(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        token: &str,
        name: &str,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        let name = clean_name(name)?;
        let now = self.now();
        let (id, user, kind) = in_tx(store, |c| {
            let row: Option<(Ulid, i64, Option<i64>, bool)> = c.opt(
                "SELECT id, expires_ms, used_ms, recovery FROM setup_links WHERE token_hash = ?1",
                [token_hash(Kind::Setup, token)],
            )?;
            let (id, expires, used, recovery) = row.ok_or(Error::Unknown)?;
            if used.is_some() {
                return Err(Error::Used);
            }
            if recovery {
                let user = super::rescue::redeem(c, hook, id, expires, now)?;
                return Ok(user.map(|u| (id, u, Kind::Recovery)));
            }
            let refusal = if now >= expires {
                Some(Error::Expired)
            } else {
                target(c).err()
            };
            if let Some(e) = refusal {
                burn(c, hook, Kind::Setup, id, now, Some(&e))?;
                return Ok(Err(e));
            }
            let user = match target(c)? {
                Some(u) => u,
                None => rbac::create_first_owner(c, &RbacBridge(hook), name)?,
            };
            c.execute(
                "UPDATE setup_links SET used_ms = ?2, user_id = ?3 WHERE id = ?1",
                (id, now, user),
            )?;
            let ev = Event::Redeemed {
                kind: Kind::Setup,
                id,
                user: Some(user),
                refused: None,
            };
            hook.record(c, &ev)?;
            Ok(Ok((id, user, Kind::Setup)))
        })??;
        self.start_for(store, kind, id, user)
    }

    /// Finish the owner's passkey registration; returns `(owner, passkey)`.
    pub fn finish_setup(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<(Ulid, Ulid)> {
        let kind = super::rescue::kind_of(store, challenge)?;
        self.finish_for(store, hook, kind, challenge, resp, label)
    }
}
