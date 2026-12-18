//! In-memory test Sealer: fresh random keys per instance (no fixed key anywhere), built on
//! the crate's existing hmac + sha2 (no new dependency). Encrypt-then-MAC: keystream =
//! HMAC(enc, nonce || block), tag = HMAC(auth, nonce || ct). Test double only; the host's
//! real sealer is the vault (XChaCha20-Poly1305).
#![allow(dead_code)]

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use hmac::{Hmac, Mac};
use lilith_plugin_sms::Sealer;
use sha2::Sha256;

type H = Hmac<Sha256>;

static N: AtomicU64 = AtomicU64::new(1);

/// 32 random bytes (std's per-instance random SipHash keys over a counter).
fn random32() -> [u8; 32] {
    let rs = RandomState::new();
    let mut out = [0u8; 32];
    for chunk in out.chunks_mut(8) {
        let mut h = rs.build_hasher();
        h.write_u64(N.fetch_add(1, Ordering::Relaxed));
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    out
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = H::new_from_slice(key).unwrap();
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

pub struct MemSealer {
    enc: [u8; 32],
    auth: [u8; 32],
    mac: [u8; 32],
}

impl Default for MemSealer {
    fn default() -> Self {
        Self::new()
    }
}

impl MemSealer {
    pub fn new() -> Self {
        Self {
            enc: random32(),
            auth: random32(),
            mac: random32(),
        }
    }

    fn xor(&self, nonce: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        for (i, chunk) in data.chunks(32).enumerate() {
            let ks = hmac(&self.enc, &[nonce, &(i as u64).to_be_bytes()]);
            out.extend(chunk.iter().zip(ks).map(|(a, b)| a ^ b));
        }
        out
    }
}

impl Sealer for MemSealer {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let nonce = random32();
        let ct = self.xor(&nonce[..16], plain);
        let tag = hmac(&self.auth, &[&nonce[..16], &ct]);
        Ok([&nonce[..16], &ct, &tag].concat())
    }

    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        if sealed.len() < 48 {
            return Err("short".into());
        }
        let (nonce, rest) = sealed.split_at(16);
        let (ct, tag) = rest.split_at(rest.len() - 32);
        let mut m = H::new_from_slice(&self.auth).unwrap();
        m.update(nonce);
        m.update(ct);
        m.verify_slice(tag)
            .map_err(|_| "tag mismatch".to_string())?;
        Ok(self.xor(nonce, ct))
    }

    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String> {
        Ok(hmac(&self.mac, &[domain.as_bytes(), &[0], data]))
    }
}
