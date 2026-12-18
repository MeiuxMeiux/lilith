//! The admin list: metadata only, never a secret or hash.

use lilith_store::{Store, Ulid};

use super::mint::must;
use super::scope::decode;
use super::{in_tx, Agents, Result, Scope, MINT};

/// Metadata for the admin list. No secret, no hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    pub id: Ulid,
    pub prefix: String,
    pub label: String,
    pub scopes: Vec<Scope>,
    pub created_by: Ulid,
    pub expires_ms: i64,
    pub last_used_ms: Option<i64>,
    pub revoked_ms: Option<i64>,
}

impl Agents {
    /// Every token's metadata, newest first (needs live [`MINT`]). Writes nothing.
    pub fn list(&self, store: &Store, actor: Ulid) -> Result<Vec<TokenInfo>> {
        type Head = (Ulid, String, String, String);
        type Tail = (Ulid, i64, Option<i64>, Option<i64>);
        in_tx(store, |c| {
            must(c, actor, MINT)?;
            let sel = "FROM agent_tokens ORDER BY created_ms DESC, id DESC";
            let heads: Vec<Head> = c.all(&format!("SELECT id, prefix, label, scopes {sel}"), [])?;
            let tails: Vec<Tail> = c.all(
                &format!("SELECT created_by, expires_ms, last_used_ms, revoked_ms {sel}"),
                [],
            )?;
            Ok(heads
                .into_iter()
                .zip(tails)
                .map(|((id, prefix, label, s), (by, exp, used, rev))| TokenInfo {
                    id,
                    prefix,
                    label,
                    scopes: decode(&s),
                    created_by: by,
                    expires_ms: exp,
                    last_used_ms: used,
                    revoked_ms: rev,
                })
                .collect())
        })
    }
}
