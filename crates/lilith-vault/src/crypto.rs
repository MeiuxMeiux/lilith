//! AEAD helpers: XChaCha20-Poly1305 with a fresh random 24-byte nonce per seal.
//! Every opened plaintext comes back in a [`Zeroizing`] buffer.

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{Result, VaultError};

/// Key length for both the master key and data keys.
pub(crate) const KEY_LEN: usize = 32;
/// XChaCha20 nonce length.
pub(crate) const NONCE_LEN: usize = 24;

/// A 32-byte symmetric key, wiped on drop.
pub(crate) type KeyBytes = Zeroizing<[u8; KEY_LEN]>;

/// Fill `buf` from the OS random source.
pub(crate) fn random(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|_| VaultError::Random)
}

/// A fresh random key.
pub(crate) fn new_key() -> Result<KeyBytes> {
    let mut k = Zeroizing::new([0u8; KEY_LEN]);
    random(k.as_mut_slice())?;
    Ok(k)
}

/// Encrypt `msg` under `key`, binding `aad`. Returns (nonce, ciphertext || tag).
pub(crate) fn seal(key: &[u8; KEY_LEN], msg: &[u8], aad: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut nonce = [0u8; NONCE_LEN];
    random(&mut nonce)?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let ct = cipher
        .encrypt(&XNonce::from(nonce), Payload { msg, aad })
        .map_err(|_| VaultError::Crypto)?;
    Ok((nonce.to_vec(), ct))
}

/// Decrypt and authenticate; `None` on any mismatch (wrong key, wrong aad, tampering).
/// Callers turn `None` into a typed error: a failed open never yields bytes.
pub(crate) fn open(
    key: &[u8; KEY_LEN],
    nonce: &[u8],
    ct: &[u8],
    aad: &[u8],
) -> Option<Zeroizing<Vec<u8>>> {
    let nonce: [u8; NONCE_LEN] = nonce.try_into().ok()?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let pt = cipher
        .decrypt(&XNonce::from(nonce), Payload { msg: ct, aad })
        .ok()?;
    Some(Zeroizing::new(pt))
}

/// AAD for a secret row: the secret id, a 0 separator, then the key version (BE).
pub(crate) fn secret_aad(id: &str, version: u32) -> Vec<u8> {
    let mut a = Vec::with_capacity(id.len() + 5);
    a.extend_from_slice(id.as_bytes());
    a.push(0);
    a.extend_from_slice(&version.to_be_bytes());
    a
}

/// AAD for a wrapped data key: a domain tag plus the key version (BE).
pub(crate) fn dek_aad(version: u32) -> Vec<u8> {
    let mut a = b"lilith-vault/dek\0".to_vec();
    a.extend_from_slice(&version.to_be_bytes());
    a
}

/// Keyed fingerprint: the first 8 bytes of sha256(domain, fp_key, plaintext), hex.
/// Keyed by a value derived from the master key, so a dumped database cannot be used
/// to confirm guesses of a secret.
pub(crate) fn fingerprint(fp_key: &[u8; KEY_LEN], plaintext: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b"lilith-vault/fp\0");
    h.update(fp_key);
    h.update(plaintext);
    h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Minimum length (chars) before the last four are shown; shorter secrets show none.
pub(crate) const LAST4_MIN: usize = 12;

/// The last four characters of a UTF-8 secret of at least [`LAST4_MIN`] chars; else "".
pub(crate) fn last4(plaintext: &[u8]) -> String {
    let Ok(s) = std::str::from_utf8(plaintext) else {
        return String::new();
    };
    let n = s.chars().count();
    if n < LAST4_MIN {
        return String::new();
    }
    s.chars().skip(n - 4).collect()
}
