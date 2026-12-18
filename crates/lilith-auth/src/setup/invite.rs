//! Invites: single-use, role + expiry, minted by a live-checked `users.invite` holder.

use lilith_store::{Conn, Store, Ulid};

use super::ceremony::{burn, in_tx};
use super::token::{token, token_hash};
use super::{clean_name, AuditHook, Error, Event, Kind, Minted, Result, Setup};
use super::{INVITE, INVITE_TTL_MS};
use crate::rbac;
use crate::webauthn::CreationChallengeResponse;

/// Refuse unless `actor` may invite into `role` right now: holds `users.invite`, the
/// role exists, and (unless an owner) holds every permission of it. Role `owner`: only
/// a live owner ([`Error::OwnerInvite`] otherwise; see `owner_invite.rs`).
fn may_invite(c: &Conn<'_>, actor: Ulid, role: &str) -> Result<()> {
    if role == rbac::OWNER {
        return super::owner_invite::must_owner(c, actor);
    }
    rbac::authorize(c, actor, INVITE)?;
    let perms: Vec<(String,)> = c.all(
        "SELECT perm FROM role_perms WHERE role = ?1 AND revoked_at IS NULL",
        [role],
    )?;
    let exists = c.opt::<(String,)>("SELECT name FROM roles WHERE name = ?1", [role])?;
    if exists.is_none() {
        return Err(rbac::Error::UnknownRole(role.into()).into());
    }
    if rbac::role_of(c, actor)? != rbac::OWNER {
        for (p,) in perms {
            rbac::authorize(c, actor, &p)?;
        }
    }
    Ok(())
}

impl Setup {
    /// Mint an invite into `role` for `ttl_ms` ([`INVITE_TTL_MS`]); the token is returned
    /// once, only its hash stored. Above `member` needs a fresh step-up (SEC-A17); role
    /// `owner` is a co-owner invite (24 h, `ttl_ms` ignored, capped per day).
    pub fn mint_invite(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        stepped_up: bool,
        role: &str,
        ttl_ms: i64,
    ) -> Result<Minted> {
        if role != "member" && !stepped_up {
            return Err(Error::StepUp);
        }
        if role == rbac::OWNER {
            return self.mint_owner(store, hook, actor, stepped_up);
        }
        if !(INVITE_TTL_MS.0..=INVITE_TTL_MS.1).contains(&ttl_ms) {
            return Err(Error::BadTtl);
        }
        let (id, token, now) = (Ulid::new(), token()?, self.now());
        let expires_ms = now + ttl_ms;
        in_tx(store, |c| {
            may_invite(c, actor, role)?;
            c.execute(
                "INSERT INTO invites (id, token_hash, role, created_by, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (
                    id,
                    token_hash(Kind::Invite, &token),
                    role,
                    actor,
                    now,
                    expires_ms,
                ),
            )?;
            let ev = Event::Minted {
                kind: Kind::Invite,
                actor: Some(actor),
                id,
                role: role.into(),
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

    /// Redeem an invite: burns it (committed even when refused), re-checks the minter
    /// live, creates the user `name` with the invite's role and starts registration.
    pub fn redeem_invite(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        token: &str,
        name: &str,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        let name = clean_name(name)?;
        let now = self.now();
        let (id, user) = in_tx(store, |c| {
            let row: Option<(Ulid, String, Ulid, i64)> = c.opt(
                "SELECT id, role, created_by, expires_ms FROM invites WHERE token_hash = ?1",
                [token_hash(Kind::Invite, token)],
            )?;
            let (id, role, minter, expires) = row.ok_or(Error::Unknown)?;
            let used: (Option<i64>,) = c.one("SELECT used_ms FROM invites WHERE id = ?1", [id])?;
            if used.0.is_some() {
                return Err(Error::Used);
            }
            let refusal = if now >= expires {
                Some(Error::Expired)
            } else {
                let owner = super::owner_invite::is_owner_invite(c, id)?;
                may_invite(c, minter, if owner { rbac::OWNER } else { &role }).err()
            };
            if let Some(e) = refusal {
                burn(c, hook, Kind::Invite, id, now, Some(&e))?;
                return Ok(Err(e));
            }
            let user = Ulid::new();
            c.execute(
                "INSERT INTO users (id, display_name, role) VALUES (?1, ?2, ?3)",
                (user, name, &role),
            )?;
            c.execute(
                "UPDATE invites SET used_ms = ?2, user_id = ?3 WHERE id = ?1",
                (id, now, user),
            )?;
            let created = rbac::Event::UserCreated {
                actor: Some(minter),
                user,
                role,
            };
            hook.record(c, &Event::Rbac(created))?;
            let ev = Event::Redeemed {
                kind: Kind::Invite,
                id,
                user: Some(user),
                refused: None,
            };
            hook.record(c, &ev)?;
            Ok(Ok((id, user)))
        })??;
        self.start_for(store, Kind::Invite, id, user)
    }
}
