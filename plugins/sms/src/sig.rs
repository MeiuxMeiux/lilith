//! Inbound webhook signatures: HMAC-SHA256 over the full URL followed by every param
//! (sorted by name, then value) as `name` + `value`, hex-encoded. The plugin never holds
//! the key: the host computes the tag in the vault ([`Tag`]) and verification compares
//! it in constant time.

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// The host's MAC op: HMAC-SHA256 of the message under the webhook secret, `None` when
/// the secret is unset, ungranted or unreadable (every webhook is then refused).
pub type Tag<'a> = &'a dyn Fn(&[u8]) -> Option<[u8; 32]>;

/// Why a webhook was refused before any of it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigRefusal {
    Unsigned,
    Malformed,
    Mismatch,
    /// No webhook secret configured: everything is refused.
    NoSecret,
}

/// The canonical signed message: url, then each (sorted) param as name + value.
pub fn message(url: &str, params: &[(String, String)]) -> Vec<u8> {
    let mut sorted: Vec<&(String, String)> = params.iter().collect();
    sorted.sort();
    let mut m = url.as_bytes().to_vec();
    for (k, v) in sorted {
        m.extend_from_slice(k.as_bytes());
        m.extend_from_slice(v.as_bytes());
    }
    m
}

/// A [`Tag`] for a key the caller already holds (test rigs, the provider side).
/// An empty key yields `None`, like an unset secret.
pub fn tag_with(secret: &[u8], msg: &[u8]) -> Option<[u8; 32]> {
    if secret.is_empty() {
        return None;
    }
    let mut m = HmacSha256::new_from_slice(secret).ok()?;
    m.update(msg);
    Some(m.finalize().into_bytes().into())
}

/// Sign (provider side, for tests): hex tag, empty for an empty key.
pub fn sign(secret: &[u8], url: &str, params: &[(String, String)]) -> String {
    tag_with(secret, &message(url, params))
        .map(hex::encode)
        .unwrap_or_default()
}

fn ct_eq(a: &[u8; 32], b: &[u8]) -> bool {
    let diff = a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y));
    b.len() == 32 && std::hint::black_box(diff) == 0
}

/// Verify `sig` (hex) for `url` + `params` against the host's `tag` op. The signature
/// is parsed before the vault is asked, so junk never costs a decrypt.
pub fn verify(
    tag: Tag<'_>,
    url: &str,
    params: &[(String, String)],
    sig: Option<&str>,
) -> Result<(), SigRefusal> {
    let sig = sig.map(str::trim).filter(|s| !s.is_empty());
    let sig = sig.ok_or(SigRefusal::Unsigned)?;
    let raw = hex::decode(sig).map_err(|_| SigRefusal::Malformed)?;
    if raw.len() != 32 {
        return Err(SigRefusal::Malformed);
    }
    let want = tag(&message(url, params)).ok_or(SigRefusal::NoSecret)?;
    if ct_eq(&want, &raw) {
        Ok(())
    } else {
        Err(SigRefusal::Mismatch)
    }
}
