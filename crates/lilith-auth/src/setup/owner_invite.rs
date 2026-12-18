//! Co-owner invites: minted only by a live, stepped-up owner holding `users.invite`;
//! single-use, 24 h, at most [`OWNER_INVITES_PER_DAY`] per rolling day site-wide. Stored
//! as an `invites` row with role `member` (its CHECK still refuses owner) marked in
//! `owner_invites`. Redeem re-checks the minter and makes a passkey-less member; the role
//! turns owner only when the passkey ceremony finishes, after another live minter check.
//! Mint, revoke, redeem and promotion are audited; no event holds the token.

use lilith_store::{Conn, Store, Ulid};

use super::ceremony::in_tx;
use super::token::{token, token_hash};
use super::{AuditHook, Error, Event, Kind, Minted, OwnerStep, Result, Setup, INVITE};
use crate::rbac::{self, OWNER};

/// An owner invite's lifetime: 24 hours.
pub const OWNER_INVITE_TTL_MS: i64 = 24 * 60 * 60 * 1000;
/// Owner invites minted per rolling 24 h, site-wide.
pub const OWNER_INVITES_PER_DAY: i64 = 3;

/// Refuse unless `actor` is a live owner holding `users.invite`.
pub(super) fn must_owner(c: &Conn<'_>, actor: Ulid) -> Result<()> {
    rbac::authorize(c, actor, INVITE)?;
    if rbac::role_of(c, actor)? != OWNER {
        return Err(Error::OwnerInvite);
    }
    Ok(())
}

/// Whether invite `id` is an owner invite.
pub(super) fn is_owner_invite(c: &Conn<'_>, id: Ulid) -> Result<bool> {
    let sql = "SELECT invite_id FROM owner_invites WHERE invite_id = ?1";
    Ok(c.opt::<(Ulid,)>(sql, [id])?.is_some())
}

impl Setup {
    /// Mint an owner invite (called by [`Setup::mint_invite`] for role `owner`).
    pub(super) fn mint_owner(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        stepped_up: bool,
    ) -> Result<Minted> {
        if !stepped_up {
            return Err(Error::StepUp);
        }
        let (id, token, now) = (Ulid::new(), token()?, self.now());
        let expires_ms = now + OWNER_INVITE_TTL_MS;
        in_tx(store, |c| {
            must_owner(c, actor)?;
            let day = now - OWNER_INVITE_TTL_MS;
            let sql = "SELECT COUNT(*) FROM owner_invites WHERE created_ms > ?1";
            if c.one::<(i64,)>(sql, [day])?.0 >= OWNER_INVITES_PER_DAY {
                return Err(Error::OwnerInviteCap);
            }
            c.execute(
                "INSERT INTO invites (id, token_hash, role, created_by, created_ms, expires_ms)
                 VALUES (?1, ?2, 'member', ?3, ?4, ?5)",
                (id, token_hash(Kind::Invite, &token), actor, now, expires_ms),
            )?;
            let sql = "INSERT INTO owner_invites (invite_id, created_ms) VALUES (?1, ?2)";
            c.execute(sql, (id, now))?;
            let ev = Event::Minted {
                kind: Kind::Invite,
                actor: Some(actor),
                id,
                role: OWNER.into(),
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

    /// Revoke an unused owner invite (live owner, fresh step-up); it can never be redeemed.
    pub fn revoke_owner_invite(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        stepped_up: bool,
        id: Ulid,
    ) -> Result<()> {
        if !stepped_up {
            return Err(Error::StepUp);
        }
        let now = self.now();
        in_tx(store, |c| {
            must_owner(c, actor)?;
            if !is_owner_invite(c, id)? {
                return Err(Error::Unknown);
            }
            let used: (Option<i64>,) = c.one("SELECT used_ms FROM invites WHERE id = ?1", [id])?;
            if used.0.is_some() {
                return Err(Error::Used);
            }
            c.execute("UPDATE invites SET used_ms = ?2 WHERE id = ?1", (id, now))?;
            let sql = "UPDATE owner_invites SET revoked_ms = ?2 WHERE invite_id = ?1";
            c.execute(sql, (id, now))?;
            Ok(hook.record(c, &OwnerStep::event("invite_revoked", actor, None, id))?)
        })
    }

    /// After an owner invite's ceremony: a still-live minter makes `user` owner (once).
    pub(super) fn promote_owner(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        user: Ulid,
    ) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            let row: Option<(Ulid, Ulid)> = c.opt(
                "SELECT i.id, i.created_by FROM invites i
                 JOIN owner_invites o ON o.invite_id = i.id
                 WHERE i.user_id = ?1 AND i.done_ms IS NOT NULL
                   AND o.promoted_ms IS NULL AND o.revoked_ms IS NULL",
                [user],
            )?;
            let Some((id, minter)) = row else {
                return Ok(());
            };
            let sql = "UPDATE owner_invites SET promoted_ms = ?2 WHERE invite_id = ?1";
            c.execute(sql, (id, now))?;
            if must_owner(c, minter).is_err() {
                // Fails closed: any refusal (or read error) leaves the user a member.
                let ev = OwnerStep::event("promotion_refused", minter, Some(user), id);
                return Ok(hook.record(c, &ev)?);
            }
            c.execute(
                "UPDATE users SET role = 'owner', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1 AND deleted_at IS NULL",
                [user],
            )?;
            let (from, to) = ("member".into(), OWNER.into());
            let changed = rbac::Event::RoleChanged {
                actor: minter,
                user,
                from,
                to,
            };
            hook.record(c, &Event::Rbac(changed))?;
            Ok(hook.record(c, &OwnerStep::event("promoted", minter, Some(user), id))?)
        })
    }
}
