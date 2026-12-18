//! OAuth helpers: PKCE (RFC 7636, S256), the anti-forgery state, URL encoding and the
//! deterministic event id (base32hex alphabet) a lost write can be found again by.

use sha2::{Digest, Sha256};

use crate::error::{CalError, Result};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
pub fn b64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..=c.len() {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// 32 random bytes as base64url (43 chars): a PKCE verifier or a state.
pub(crate) fn random() -> Result<String> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| CalError::Invalid(e.to_string()))?;
    Ok(b64url(&raw))
}

/// The S256 challenge for `verifier`.
pub fn challenge(verifier: &str) -> String {
    b64url(&Sha256::digest(verifier.as_bytes()))
}

/// The remote event id for a booked entry: `li` + SHA-256 hex of the uid (all of it in
/// Google's base32hex alphabet), so a retried insert hits the same event.
pub fn event_id(uid: &str) -> String {
    format!("li{}", crate::store::sha_hex(uid))
}

/// Percent-encode for a query string or a form body (RFC 3986 unreserved kept).
pub(crate) fn pct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `k=v&k=v`, each part encoded.
pub(crate) fn query(pairs: &[(&str, &str)]) -> String {
    let parts: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}={}", pct(k), pct(v)))
        .collect();
    parts.join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc7636_appendix_b() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(challenge(v), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(b64url(b"f"), "Zg");
        assert_eq!(b64url(b"foob"), "Zm9vYg");
        assert_eq!(random().unwrap().len(), 43);
        assert_eq!(pct("a b/é"), "a%20b%2F%C3%A9");
    }
}
