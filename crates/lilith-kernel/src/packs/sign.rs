//! Optional Ed25519 signature: `pack.sig` = `key <64 hex>` and `sig <128 hex>` lines over
//! [`digest`] of every other entry. Only public keys ever enter here.

use ed25519_dalek::{Signature as EdSig, VerifyingKey};
use sha2::{Digest, Sha256};

use super::{unzip::Entry, Reject};

/// Name of the signature entry; it is excluded from the digest.
pub const SIG_FILE: &str = "pack.sig";

/// What the panel shows about a pack's signer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signature {
    Unsigned,
    /// Signature verified. `trusted` = the key is in the installer's trusted list.
    Signed {
        fingerprint: String,
        trusted: bool,
    },
}

impl Signature {
    pub fn fingerprint(&self) -> Option<&str> {
        match self {
            Signature::Signed { fingerprint, .. } => Some(fingerprint),
            Signature::Unsigned => None,
        }
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// `ed25519:` + first 16 bytes of sha256(public key), hex.
pub fn fingerprint(public_key: &[u8; 32]) -> String {
    format!("ed25519:{}", hex(&Sha256::digest(public_key)[..16]))
}

/// sha256 over (name, NUL, length, sha256(bytes)) of every entry but `pack.sig`, by name.
pub fn digest(entries: &[Entry]) -> [u8; 32] {
    let mut list: Vec<&Entry> = entries.iter().filter(|e| e.name != SIG_FILE).collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    let mut h = Sha256::new();
    for e in list {
        h.update(e.name.as_bytes());
        h.update([0]);
        h.update((e.bytes.len() as u64).to_be_bytes());
        h.update(Sha256::digest(&e.bytes));
    }
    h.finalize().into()
}

/// The text of a `pack.sig` (used by signing tools and tests).
pub fn sig_file(public_key: &[u8; 32], signature: &[u8; 64]) -> String {
    format!("key {}\nsig {}\n", hex(public_key), hex(signature))
}

/// Verify `pack.sig` if present. A present but bad signature is a rejection.
pub fn check(entries: &[Entry], trusted: &[[u8; 32]]) -> Result<Signature, Reject> {
    let Some(sig) = entries.iter().find(|e| e.name == SIG_FILE) else {
        return Ok(Signature::Unsigned);
    };
    let bad = |m: &str| Reject::Signature(m.into());
    let text = std::str::from_utf8(&sig.bytes).map_err(|_| bad("not utf-8"))?;
    let (mut key, mut s) = (None, None);
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("key", v)) => key = unhex::<32>(v),
            Some(("sig", v)) => s = unhex::<64>(v),
            _ if line.trim().is_empty() => {}
            _ => return Err(bad("unexpected line")),
        }
    }
    let (key, s) = (key.ok_or_else(|| bad("key"))?, s.ok_or_else(|| bad("sig"))?);
    let vk = VerifyingKey::from_bytes(&key).map_err(|_| bad("invalid public key"))?;
    vk.verify_strict(&digest(entries), &EdSig::from_bytes(&s))
        .map_err(|_| bad("does not verify"))?;
    Ok(Signature::Signed {
        fingerprint: fingerprint(&key),
        trusted: trusted.contains(&key),
    })
}
