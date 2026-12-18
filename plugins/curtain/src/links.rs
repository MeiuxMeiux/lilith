//! Preview link rows and the small helpers the service shares: token digest,
//! randomness and audit events.

use lilith_store::{AuditEvent, FromRow};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::gate::is_token;
use crate::{Curtain, Error, Result};

/// One preview link as the owner sees it (never the token or its hash).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub id: String,
    pub label: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub uses: i64,
}

const COLS: &str = "id, label, created_at, expires_at, revoked_at, last_used_at, uses";

impl FromRow for Link {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            label: r.get(1)?,
            created_at: r.get(2)?,
            expires_at: r.get(3)?,
            revoked_at: r.get(4)?,
            last_used_at: r.get(5)?,
            uses: r.get(6)?,
        })
    }
}

/// SHA-256 hex of a token.
pub fn digest(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn random_hex(n: usize) -> Result<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|_| Error::Bad("no randomness"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

pub(crate) fn event(
    actor: &str,
    action: &str,
    target: &str,
    data: serde_json::Value,
) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: data.to_string(),
    })
}

impl Curtain {
    /// Every link, newest first.
    pub fn links(&self) -> Result<Vec<Link>> {
        let q = format!("SELECT {COLS} FROM curtain_links ORDER BY created_at DESC, id");
        Ok(self.store.read(|c| c.all::<Link>(&q, ()))?)
    }

    /// The live link's expiry for `token` (not revoked, not expired), read only.
    pub fn valid(&self, token: &str) -> Option<i64> {
        if !is_token(token) {
            return None;
        }
        let q = "SELECT expires_at FROM curtain_links
                 WHERE token_hash = ?1 AND revoked_at IS NULL AND expires_at > ?2";
        self.store
            .read(|c| c.opt::<(i64,)>(q, (digest(token), (self.now)())))
            .ok()
            .flatten()
            .map(|r| r.0)
    }

    /// Walk through the preview door: counts the use, returns seconds left.
    pub fn enter(&self, token: &str) -> Option<i64> {
        let exp = self.valid(token)?;
        let now = (self.now)();
        let q = "UPDATE curtain_links SET uses = uses + 1, last_used_at = ?1 WHERE token_hash = ?2";
        self.store
            .write(|c| c.execute(q, (now, digest(token))))
            .ok()?;
        Some(((exp - now) / 1000).max(1))
    }
}
