//! Owner recovery link: minted only by the operator on the box (the product binary's
//! `setup-link --recovery`), never by a route. Same table, 30-minute TTL, tagged hash
//! and supersede rule as the setup link, but bound at mint to the existing owner:
//! redeeming adds a passkey to that owner and never creates a user. Every step is
//! audited as [`Kind::Recovery`].

use lilith_store::{Conn, Store, Ulid};

use super::ceremony::{burn, in_tx};
use super::first::target;
use super::token::{token, token_hash};
use super::{AuditHook, Error, Event, Kind, Minted, Result, Setup, SETUP_TTL_MS};
use crate::rbac;

/// The oldest live owner, once setup is finished; [`Error::NoOwner`] before that.
fn owner(c: &Conn<'_>) -> Result<Ulid> {
    match target(c) {
        Ok(_) => return Err(Error::NoOwner),
        Err(Error::OwnerExists) => {}
        Err(e) => return Err(e),
    }
    let sql = "SELECT id FROM users WHERE role = ?1 AND deleted_at IS NULL ORDER BY id LIMIT 1";
    let row: Option<(Ulid,)> = c.opt(sql, [rbac::OWNER])?;
    Ok(row.ok_or(Error::NoOwner)?.0)
}

/// `Recovery` when `challenge` belongs to a recovery link, else `Setup`.
pub(super) fn kind_of(store: &Store, challenge: Ulid) -> Result<Kind> {
    let sql = "SELECT recovery FROM setup_links WHERE challenge_id = ?1";
    let r: Option<(bool,)> = store.read(|c| c.opt(sql, [challenge]))?;
    Ok(if r.is_some_and(|r| r.0) {
        Kind::Recovery
    } else {
        Kind::Setup
    })
}

/// Redeem recovery link `id` (unused, checked by the caller) inside its transaction.
/// Refusals burn the link and come back as the inner `Err`.
pub(super) fn redeem(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    id: Ulid,
    expires: i64,
    now: i64,
) -> Result<Result<Ulid>> {
    let sql = "SELECT user_id FROM setup_links WHERE id = ?1";
    let (bound,): (Ulid,) = c.one(sql, [id])?;
    let refusal = if now >= expires {
        Some(Error::Expired)
    } else {
        match owner(c) {
            Ok(o) if o == bound => None,
            Ok(_) => Some(Error::NoOwner),
            Err(e) => Some(e),
        }
    };
    if let Some(e) = refusal {
        burn(c, hook, Kind::Recovery, id, now, Some(&e))?;
        return Ok(Err(e));
    }
    c.execute(
        "UPDATE setup_links SET used_ms = ?2 WHERE id = ?1",
        (id, now),
    )?;
    let ev = Event::Redeemed {
        kind: Kind::Recovery,
        id,
        user: Some(bound),
        refused: None,
    };
    hook.record(c, &ev)?;
    Ok(Ok(bound))
}

impl Setup {
    /// Mint an owner recovery link (operator only). Refused with [`Error::NoOwner`] while
    /// setup is unfinished (mint the setup link instead). Earlier unused setup and
    /// recovery links are superseded. Return the token to print once; never log it.
    pub fn mint_recovery(&self, store: &Store, hook: &dyn AuditHook) -> Result<Minted> {
        let (id, token, now) = (Ulid::new(), token()?, self.now());
        let expires_ms = now + SETUP_TTL_MS;
        in_tx(store, |c| {
            let user = owner(c)?;
            c.execute(
                "UPDATE setup_links SET used_ms = ?1 WHERE used_ms IS NULL",
                [now],
            )?;
            c.execute(
                "INSERT INTO setup_links (id, token_hash, created_ms, expires_ms, user_id, recovery)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                (id, token_hash(Kind::Setup, &token), now, expires_ms, user),
            )?;
            let ev = Event::Minted {
                kind: Kind::Recovery,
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
}
