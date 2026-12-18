//! The owner's age identity (BETA-E2E-02a): entered once in the backups panel after a
//! step-up, kept only as vault-sealed ciphertext in `backups_keys` (append-only, newest
//! row wins). Runs seal to its public recipient; restores open with it. What leaves this
//! module is the recipient (public) and the secret's last four characters, never more.

use std::str::FromStr;

use lilith_store::{params, Conn, Store, Ulid};

use crate::{Error, Result};

/// The current key as the panel may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInfo {
    /// The public `age1...` recipient every run seals to.
    pub recipient: String,
    /// Last four characters of the secret identity.
    pub last4: String,
}

/// Vault sealing for this plugin's `age-identity` purpose (the host's seal port).
pub trait Sealer: Send + Sync {
    fn seal(&self, plain: &[u8]) -> std::result::Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
}

/// Parse `secret` as an `AGE-SECRET-KEY-1...` x25519 identity (anything else refused,
/// and the refusal never echoes the input).
pub fn parse(secret: &str) -> Result<age::x25519::Identity> {
    age::x25519::Identity::from_str(secret.trim())
        .map_err(|_| Error::Config("not an AGE-SECRET-KEY-1... x25519 identity"))
}

/// The newest key, if one was entered.
pub fn current(store: &Store) -> Result<Option<KeyInfo>> {
    let row: Option<(String, String)> = store.read(|c| {
        c.opt(
            "SELECT recipient, last4 FROM backups_keys ORDER BY at DESC, id DESC LIMIT 1",
            [],
        )
    })?;
    Ok(row.map(|(recipient, last4)| KeyInfo { recipient, last4 }))
}

/// Seal and store `secret` as the current key; `audit` runs on the same transaction.
pub fn put(
    store: &Store,
    sealer: &dyn Sealer,
    actor: &str,
    at_ms: i64,
    secret: &str,
    audit: impl FnOnce(&Conn<'_>, &KeyInfo) -> lilith_store::Result<()>,
) -> Result<KeyInfo> {
    let secret = secret.trim();
    let identity = parse(secret)?;
    let info = KeyInfo {
        recipient: identity.to_public().to_string(),
        last4: secret
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect(),
    };
    let sealed = sealer.seal(secret.as_bytes()).map_err(Error::Encrypt)?;
    let id = Ulid::new().to_string();
    store.write(|c| {
        c.execute(
            "INSERT INTO backups_keys (id, at, actor, recipient, last4, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, at_ms, actor, info.recipient, info.last4, sealed],
        )?;
        audit(c, &info)
    })?;
    Ok(info)
}

/// The current identity, opened through the vault (`None`: no key entered yet).
pub fn identity(store: &Store, sealer: &dyn Sealer) -> Result<Option<age::x25519::Identity>> {
    let row: Option<(Vec<u8>,)> = store.read(|c| {
        c.opt(
            "SELECT sealed FROM backups_keys ORDER BY at DESC, id DESC LIMIT 1",
            [],
        )
    })?;
    let Some((sealed,)) = row else {
        return Ok(None);
    };
    let mut plain = sealer.open(&sealed).map_err(Error::Decrypt)?;
    let parsed = std::str::from_utf8(&plain)
        .map_err(|_| Error::Decrypt("sealed key is not text".into()))
        .and_then(parse);
    plain.fill(0);
    parsed.map(Some)
}
