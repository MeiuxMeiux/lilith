//! Token text: `lat_<prefix>_<secret>`. The prefix (12 hex) is a public lookup id; the
//! secret is 32 random bytes (64 hex). Stored: `SHA-256("lilith-agent\0" || token)`.

use sha2::{Digest, Sha256};

use super::{Error, Result};

/// Leading tag of every agent token.
pub const TAG: &str = "lat_";
/// HTTP auth scheme agents present the token under: `Authorization: Bearer lat_...`.
pub const SCHEME: &str = "Bearer";

const PREFIX_HEX: usize = 12;
const SECRET_HEX: usize = 64;

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    Ok(b)
}

/// A fresh `(prefix, token)`.
pub(super) fn fresh() -> Result<(String, String)> {
    let prefix = hex::encode(random::<{ PREFIX_HEX / 2 }>()?);
    let secret = hex::encode(random::<{ SECRET_HEX / 2 }>()?);
    let token = format!("{TAG}{prefix}_{secret}");
    Ok((prefix, token))
}

/// What the database stores for `token`.
pub(super) fn hash(token: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"lilith-agent\0");
    h.update(token.as_bytes());
    h.finalize().into()
}

fn lower_hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The prefix of a well-formed token, checked before any lookup.
pub(super) fn prefix_of(token: &str) -> Option<&str> {
    let rest = token.strip_prefix(TAG)?;
    let (prefix, secret) = rest.split_once('_')?;
    (lower_hex(prefix, PREFIX_HEX) && lower_hex(secret, SECRET_HEX)).then_some(prefix)
}

/// The token from an `Authorization` header value (`Bearer lat_...`), if well-formed.
pub fn from_auth_header(value: &str) -> Option<&str> {
    let (scheme, tok) = value.trim().split_once(' ')?;
    let tok = tok.trim();
    (scheme.eq_ignore_ascii_case(SCHEME) && prefix_of(tok).is_some()).then_some(tok)
}
