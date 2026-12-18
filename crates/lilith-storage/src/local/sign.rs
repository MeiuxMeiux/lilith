//! HMAC-SHA256 signed, expiring local paths: `/_storage/<key>?exp=<unix>&sig=<hex>`.

use crate::key::to_hex;
use crate::{ObjectKey, Result, SigningKey, StorageError};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// URL prefix for signed local paths.
pub const PREFIX: &str = "/_storage/";

fn mac(key: &ObjectKey, exp: u64, signing_key: &SigningKey) -> HmacSha256 {
    let mut m = HmacSha256::new_from_slice(signing_key.bytes()).expect("hmac takes any key length");
    m.update(key.as_str().as_bytes());
    m.update(b"\n");
    m.update(exp.to_string().as_bytes());
    m
}

/// Build the signed path.
pub(crate) fn sign(key: &ObjectKey, exp: u64, signing_key: &SigningKey) -> String {
    let sig = to_hex(&mac(key, exp, signing_key).finalize().into_bytes());
    format!("{PREFIX}{key}?exp={exp}&sig={sig}")
}

/// Check a signed path's parts: constant-time signature compare, then expiry.
pub fn verify(
    key: &ObjectKey,
    exp: u64,
    sig_hex: &str,
    now_unix: u64,
    signing_key: &SigningKey,
) -> Result<()> {
    let sig = from_hex(sig_hex).ok_or(StorageError::BadSignature)?;
    mac(key, exp, signing_key)
        .verify_slice(&sig)
        .map_err(|_| StorageError::BadSignature)?;
    if now_unix >= exp {
        return Err(StorageError::Expired);
    }
    Ok(())
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}
