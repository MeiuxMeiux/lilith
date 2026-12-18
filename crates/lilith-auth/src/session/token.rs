//! Tokens, hashes, CSRF derivation and the cookie header.
//!
//! - A session token is 32 random bytes, hex-encoded; it lives only in the cookie.
//! - The database holds `SHA-256("lilith-session\0" || token)`.
//! - The CSRF token is `SHA-256("lilith-csrf\0" || token)`, hex: bound to the session,
//!   changes on every rotation, and cannot be derived from the stored hash.
//! - All comparisons of secret material are constant-time.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::{Error, Result};

/// The cookie name. `__Host-` makes browsers demand Secure, Path=/ and no Domain.
pub const COOKIE: &str = "__Host-lilith_session";

/// Request header carrying the CSRF token on unsafe methods.
pub const CSRF_HEADER: &str = "x-csrf-token";

/// A fresh random token (64 hex chars).
pub(super) fn new_token() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    Ok(hex::encode(b))
}

fn tagged(tag: &[u8], token: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(tag);
    h.update(token.as_bytes());
    h.finalize().into()
}

/// What the database stores for `token`.
pub(super) fn hash(token: &str) -> Vec<u8> {
    tagged(b"lilith-session\0", token).to_vec()
}

/// The CSRF token for the session holding `token`.
pub fn csrf_for(token: &str) -> String {
    hex::encode(tagged(b"lilith-csrf\0", token))
}

/// Constant-time equality (length leaks; contents do not).
pub fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Well-formed token: exactly 64 lowercase hex chars. Checked before any lookup.
pub(super) fn well_formed(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `Set-Cookie` value issuing `token` for `max_age_s` seconds. Never sets `Domain`.
pub fn set_cookie(token: &str, max_age_s: i64) -> String {
    format!("{COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={max_age_s}")
}

/// `Set-Cookie` value that clears the session cookie.
pub fn clear_cookie() -> String {
    set_cookie("", 0)
}

/// The session token from a `Cookie` header value, if present and well-formed.
pub fn from_cookie_header(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v)
        .filter(|v| well_formed(v))
}
