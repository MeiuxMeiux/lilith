//! Per-request verification. Reads, decides, and writes only on success.
//! Review G2: a malformed token, an unknown prefix or a wrong secret is refused from a
//! plain read, before the write transaction, so junk on a public route never queues
//! for the writer. Only a token whose hash matches enters [`in_tx`] (which re-checks).

use lilith_store::{Store, Ulid};
use subtle::ConstantTimeEq;

use super::scope::decode;
use super::AUDIT_EVERY_MS;
use super::{holds, in_tx, token, Agents, AuditHook, Error, Event, Principal, Result, Scope};

/// Compared against when the prefix is unknown, so both paths hash and compare.
const DUMMY: [u8; 32] = [0u8; 32];

impl Agents {
    /// Verify `presented` for one request needing `need`. Checks, in order: shape,
    /// prefix + constant-time hash (one [`Error::Invalid`] for any mismatch), revoked,
    /// expired, scope granted, minter still live and still holding the permission.
    /// On success touches `last_used_ms` and audits at most once per minute per token.
    pub fn verify(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        presented: &str,
        need: Scope,
    ) -> Result<Principal> {
        let now = self.now();
        let digest = token::hash(presented);
        let prefix = token::prefix_of(presented).unwrap_or("");
        if !cheap_match(store, prefix, &digest)? {
            return Err(Error::Invalid);
        }
        in_tx(store, |c| {
            let head: Option<(Ulid, Vec<u8>, String, Ulid)> = c.opt(
                "SELECT id, token_hash, scopes, created_by FROM agent_tokens WHERE prefix = ?1",
                [prefix],
            )?;
            let stored = head.as_ref().map_or(&DUMMY[..], |h| &h.1[..]);
            let same: bool = digest.ct_eq(stored).into();
            let (id, scopes, minter) = match head {
                Some((id, _, s, by)) if same && !prefix.is_empty() => (id, s, by),
                _ => return Err(Error::Invalid),
            };
            let (expires, revoked, audited): (i64, Option<i64>, Option<i64>) = c.one(
                "SELECT expires_ms, revoked_ms, last_audit_ms FROM agent_tokens WHERE id = ?1",
                [id],
            )?;
            if revoked.is_some() {
                return Err(Error::Revoked);
            }
            if now >= expires {
                return Err(Error::Expired);
            }
            if !decode(&scopes).contains(&need) {
                return Err(Error::NotGranted(need));
            }
            if !holds(c, minter, need.perm())? {
                return Err(Error::Forbidden(need.perm().into()));
            }
            let audit = audited.is_none_or(|t| now - t >= AUDIT_EVERY_MS);
            c.execute(
                "UPDATE agent_tokens SET last_used_ms = ?2,
                 last_audit_ms = CASE WHEN ?3 THEN ?2 ELSE last_audit_ms END WHERE id = ?1",
                (id, now, audit),
            )?;
            if audit {
                hook.record(c, &Event::Used { id, scope: need })?;
            }
            Ok(Principal {
                token: id,
                minted_by: minter,
                scope: need,
            })
        })
    }
}

/// The read-only pre-check: does a token with this prefix exist and hash the same? Hashes
/// and compares on every path (DUMMY when the prefix is unknown or malformed).
fn cheap_match(store: &Store, prefix: &str, digest: &[u8; 32]) -> Result<bool> {
    let q = "SELECT token_hash FROM agent_tokens WHERE prefix = ?1";
    let stored: Option<(Vec<u8>,)> = store.read(|c| c.opt(q, [prefix]))?;
    let stored = stored.as_ref().map_or(&DUMMY[..], |h| &h.0[..]);
    let same: bool = digest.ct_eq(stored).into();
    Ok(same && !prefix.is_empty())
}
