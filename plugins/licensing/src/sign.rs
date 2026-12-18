//! Signed lease text and verification with the public key alone.
//!
//! Text = canonical JSON, `\n`, `sig:` + 128 hex chars (Ed25519 over the JSON bytes).
//! Public key text = `ed25519:` + 64 hex chars. Clients embed only that.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

use crate::lease::{Lease, LeaseError, Status, MAX_LEASE_BYTES};

pub const PUBLIC_PREFIX: &str = "ed25519:";
const SIG_PREFIX: &str = "\nsig:";

/// Sign a lease; returns the lease text.
pub fn sign(key: &SigningKey, lease: &Lease) -> String {
    let body = lease.canonical();
    let sig = key.sign(body.as_bytes());
    format!("{body}{SIG_PREFIX}{}", crate::hex(&sig.to_bytes()))
}

/// The exportable public key text.
pub fn public_text(key: &VerifyingKey) -> String {
    format!("{PUBLIC_PREFIX}{}", crate::hex(key.as_bytes()))
}

/// Parse `ed25519:<hex>`.
pub fn parse_public(text: &str) -> Result<VerifyingKey, LeaseError> {
    let hex = text
        .trim()
        .strip_prefix(PUBLIC_PREFIX)
        .ok_or(LeaseError::Malformed)?;
    let b: [u8; 32] = unhex(hex).ok_or(LeaseError::Malformed)?;
    VerifyingKey::from_bytes(&b).map_err(|_| LeaseError::Malformed)
}

/// Verify lease text against the public key, the expected product and the clock.
/// Text over [`MAX_LEASE_BYTES`] is refused before any split or signature check.
pub fn verify(
    public: &VerifyingKey,
    product: &str,
    text: &str,
    now: i64,
) -> Result<(Lease, Status), LeaseError> {
    if text.len() > MAX_LEASE_BYTES {
        return Err(LeaseError::Malformed);
    }
    let (body, sig) = text.rsplit_once(SIG_PREFIX).ok_or(LeaseError::Malformed)?;
    let sig: [u8; 64] = unhex(sig.trim_end()).ok_or(LeaseError::Malformed)?;
    let sig = Signature::from_bytes(&sig);
    public
        .verify_strict(body.as_bytes(), &sig)
        .map_err(|_| LeaseError::Signature)?;
    let lease = Lease::from_canonical(body)?;
    if lease.product != product {
        return Err(LeaseError::Product);
    }
    let status = lease.status(now)?;
    Ok((lease, status))
}

/// Lowercase hex only, so each signature and key has exactly one spelling.
fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let b = s.as_bytes();
    if b.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = (nibble(b[2 * i])? << 4) | nibble(b[2 * i + 1])?;
    }
    Some(out)
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}
