//! Mint and revoke. All checks run before the first write, inside one transaction.

use lilith_store::{Conn, Store, Ulid};

use super::scope::{decode, encode};
use super::{holds, in_tx, token, Agents, AuditHook, Error, Event, Result, Scope, MINT, TTL_MS};
use crate::session::Session;

/// A fresh agent token. Show `token` once; `Debug` hides it.
#[derive(Clone)]
pub struct Minted {
    pub id: Ulid,
    pub prefix: String,
    pub token: String,
    pub expires_ms: i64,
}

impl std::fmt::Debug for Minted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Minted")
            .field("id", &self.id)
            .field("prefix", &self.prefix)
            .field("expires_ms", &self.expires_ms)
            .finish_non_exhaustive()
    }
}

pub(super) fn must(c: &Conn<'_>, user: Ulid, perm: &str) -> Result<()> {
    match holds(c, user, perm)? {
        true => Ok(()),
        false => Err(Error::Forbidden(perm.into())),
    }
}

impl Agents {
    /// Mint a token for `label` with `scopes`, valid `ttl_ms`. Needs a live [`MINT`]
    /// holder stepped up within 5 minutes who also holds every scope's permission.
    pub fn mint(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        by: &Session,
        label: &str,
        scopes: &[Scope],
        ttl_ms: i64,
    ) -> Result<Minted> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 64 || label.chars().any(char::is_control) {
            return Err(Error::BadLabel);
        }
        if scopes.is_empty() {
            return Err(Error::NoScopes);
        }
        if !(TTL_MS.0..=TTL_MS.1).contains(&ttl_ms) {
            return Err(Error::BadTtl);
        }
        if !by.stepped_up() {
            return Err(Error::StepUp);
        }
        let (now, (prefix, tok)) = (self.now(), token::fresh()?);
        in_tx(store, |c| {
            must(c, by.user, MINT)?;
            for s in scopes {
                must(c, by.user, s.perm())?;
            }
            let (id, expires_ms, stored) = (Ulid::new(), now + ttl_ms, encode(scopes));
            c.execute(
                "INSERT INTO agent_tokens (id, prefix, token_hash, label, scopes, created_by,
                 created_ms, expires_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                (
                    id,
                    &prefix,
                    token::hash(&tok).to_vec(),
                    label,
                    &stored,
                    by.user,
                    now,
                    expires_ms,
                ),
            )?;
            let ev = Event::Minted {
                actor: by.user,
                id,
                prefix: prefix.clone(),
                scopes: decode(&stored),
                expires_ms,
            };
            hook.record(c, &ev)?;
            Ok(Minted {
                id,
                prefix: prefix.clone(),
                token: tok.clone(),
                expires_ms,
            })
        })
    }

    /// Revoke token `id` (needs live [`MINT`]); the very next use fails. Idempotent.
    pub fn revoke(&self, store: &Store, hook: &dyn AuditHook, actor: Ulid, id: Ulid) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            must(c, actor, MINT)?;
            let row: Option<(Option<i64>,)> =
                c.opt("SELECT revoked_ms FROM agent_tokens WHERE id = ?1", [id])?;
            match row {
                None => Err(Error::UnknownToken),
                Some((Some(_),)) => Ok(()),
                Some((None,)) => {
                    c.execute(
                        "UPDATE agent_tokens SET revoked_ms = ?2, revoked_by = ?3 WHERE id = ?1",
                        (id, now, actor),
                    )?;
                    Ok(hook.record(c, &Event::Revoked { actor, id })?)
                }
            }
        })
    }
}
