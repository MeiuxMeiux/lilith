//! Step 1: the app starts a handoff with its PKCE challenge.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use lilith_store::{params, Store, Ulid};
use sha2::{Digest, Sha256};

use super::{in_tx, AppHandoff, Error, Result, Started};
use crate::magic::tagged;

/// The PKCE S256 challenge for `verifier` (RFC 7636): base64url(SHA-256(verifier)).
pub fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// 32 random bytes, lowercase hex.
pub(super) fn new_token() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    Ok(hex::encode(b))
}

/// The shape of [`new_token`]: anything else never reaches the database.
pub(super) fn well_formed(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn request_hash(token: &str) -> Vec<u8> {
    tagged(b"lilith-app-handoff-request\0", token)
}

pub(super) fn code_hash(code: &str) -> Vec<u8> {
    tagged(b"lilith-app-handoff-code\0", code)
}

impl AppHandoff {
    /// Start a handoff from client `ip`. `challenge` is [`s256`] of a secret the app keeps.
    pub fn start(&self, store: &Store, challenge: &str, ip: &str) -> Result<Started> {
        if URL_SAFE_NO_PAD.decode(challenge).map(|b| b.len()) != Ok(32) {
            return Err(Error::BadChallenge);
        }
        let (now, p) = (self.now(), self.policy);
        let request = new_token()?;
        let ip = tagged(b"lilith-app-handoff-ip\0", ip.trim());
        let expires_ms = now + p.request_ttl_ms;
        in_tx(store, |c| {
            let (n,): (i64,) = c.one(
                "SELECT COUNT(*) FROM app_handoffs WHERE ip_hash = ?1 AND created_ms > ?2",
                params![ip, now - p.window_ms],
            )?;
            if n >= p.per_ip {
                return Err(Error::Limited);
            }
            c.execute(
                "INSERT INTO app_handoffs (id, request_hash, challenge, ip_hash, created_ms,
                 expires_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    Ulid::new(),
                    request_hash(&request),
                    challenge,
                    ip,
                    now,
                    expires_ms
                ],
            )?;
            Ok(())
        })?;
        Ok(Started {
            request,
            expires_ms,
        })
    }
}
