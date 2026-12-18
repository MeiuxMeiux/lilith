//! Share tokens: 24 random bytes (48 hex), only their SHA-256 is stored. Each names a
//! same-site path, expires, and can be revoked (revoked_at set; rows never deleted) by
//! its creator or a share manager ([`crate::share_revoke`]). With an audit sink, mint and
//! revoke append `echo.share.create` / `echo.share.revoke` in the same transaction.

use std::sync::Arc;

use lilith_store::{params, AuditSink, Store};
use sha2::{Digest, Sha256};

/// Milliseconds since the epoch; tests pass a hand-advanced clock.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Token entropy in bytes (the card asks for 16 or more).
pub const TOKEN_BYTES: usize = 24;
/// Default and maximum lifetime.
pub const DEFAULT_TTL_MS: i64 = 7 * 24 * 3600 * 1000;
pub const MAX_TTL_MS: i64 = 90 * 24 * 3600 * 1000;
/// Longest target path accepted.
pub const MAX_TARGET: usize = 512;

/// Why a share call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareError {
    /// Target is not a same-site path, or ttl is out of range.
    Invalid(&'static str),
    NotFound,
    Store(String),
}

impl From<lilith_store::Error> for ShareError {
    fn from(e: lilith_store::Error) -> Self {
        ShareError::Store(e.to_string())
    }
}

/// A freshly minted token: the plaintext is shown once, here only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Minted {
    pub id: String,
    pub token: String,
    pub expires_at: i64,
}

/// The share table over the host store.
#[derive(Clone)]
pub struct Shares {
    pub(crate) store: Store,
    pub(crate) clock: Clock,
    pub(crate) audit: Option<AuditSink>,
}

impl std::fmt::Debug for Shares {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shares").finish_non_exhaustive()
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// SHA-256 of the token text, hex.
pub fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// A same-site absolute path: starts with one `/`, no control chars, no backslash.
pub fn same_site(t: &str) -> bool {
    t.starts_with('/')
        && !t.starts_with("//")
        && t.len() <= MAX_TARGET
        && !t.chars().any(|c| c.is_control() || c == '\\')
}

impl Shares {
    pub fn new(store: Store, clock: Clock) -> Self {
        Self {
            store,
            clock,
            audit: None,
        }
    }

    /// Append every create and revoke to the host's audit chain through `sink`.
    pub fn with_audit(mut self, sink: AuditSink) -> Self {
        self.audit = Some(sink);
        self
    }

    /// Mint a token for `target`, valid `ttl_ms` (None = 7 days), owned by `by`.
    pub fn mint(&self, target: &str, ttl_ms: Option<i64>, by: &str) -> Result<Minted, ShareError> {
        if !same_site(target) {
            return Err(ShareError::Invalid("target must be a same-site path"));
        }
        let ttl = ttl_ms.unwrap_or(DEFAULT_TTL_MS);
        if !(1..=MAX_TTL_MS).contains(&ttl) {
            return Err(ShareError::Invalid("ttl out of range"));
        }
        let mut raw = [0u8; TOKEN_BYTES + 8];
        getrandom::fill(&mut raw).map_err(|e| ShareError::Store(e.to_string()))?;
        let (token, id) = (hex(&raw[..TOKEN_BYTES]), hex(&raw[TOKEN_BYTES..]));
        let now = (self.clock)();
        let expires_at = now.saturating_add(ttl);
        self.store.write(|c| {
            c.execute(
                "INSERT INTO echo_shares (id, token_hash, target, created_by, created_at, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, hash(&token), target, by, now, expires_at],
            )?;
            let data = serde_json::json!({ "target": target, "expires_at": expires_at });
            self.record(c, by, "create", &id, data.to_string())
        })?;
        Ok(Minted {
            id,
            token,
            expires_at,
        })
    }

    /// The target of a live token (not expired, not revoked), else `None`.
    pub fn resolve(&self, token: &str) -> Result<Option<String>, ShareError> {
        if token.len() != TOKEN_BYTES * 2 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let now = (self.clock)();
        let row: Option<(String,)> = self.store.read(|c| {
            c.opt(
                "SELECT target FROM echo_shares
                 WHERE token_hash = ?1 AND revoked_at IS NULL AND expires_at > ?2",
                params![hash(&token.to_ascii_lowercase()), now],
            )
        })?;
        Ok(row.map(|r| r.0))
    }
}
