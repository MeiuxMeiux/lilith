//! In-memory test Sealer: XChaCha20-Poly1305 with a fresh random key per instance (no
//! fixed key anywhere), HMAC-SHA256 under a second random key for lookups and tokens.

use chacha20poly1305::aead::Aead;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use mail::lists::Sealer;
use sha2::{Digest, Sha256};

pub struct MemSealer {
    seal_key: [u8; 32],
    mac_key: [u8; 32],
}

impl MemSealer {
    pub fn new() -> Self {
        let (mut seal_key, mut mac_key) = ([0u8; 32], [0u8; 32]);
        getrandom::fill(&mut seal_key).unwrap();
        getrandom::fill(&mut mac_key).unwrap();
        Self { seal_key, mac_key }
    }
}

impl Sealer for MemSealer {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
        let c = XChaCha20Poly1305::new((&self.seal_key).into());
        let ct = c
            .encrypt(&XNonce::from(nonce), plain)
            .map_err(|e| e.to_string())?;
        Ok([nonce.as_slice(), &ct].concat())
    }

    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let (n, ct) = sealed.split_at_checked(24).ok_or("short")?;
        let nonce: [u8; 24] = n.try_into().map_err(|_| "nonce")?;
        let c = XChaCha20Poly1305::new((&self.seal_key).into());
        c.decrypt(&XNonce::from(nonce), ct)
            .map_err(|e| e.to_string())
    }

    fn mac(&self, domain: &str, data: &[u8]) -> [u8; 32] {
        let (mut ipad, mut opad) = ([0x36u8; 64], [0x5cu8; 64]);
        for (i, k) in self.mac_key.iter().enumerate() {
            ipad[i] ^= k;
            opad[i] ^= k;
        }
        let inner = Sha256::new()
            .chain_update(ipad)
            .chain_update(domain.as_bytes())
            .chain_update([0u8])
            .chain_update(data)
            .finalize();
        Sha256::new()
            .chain_update(opad)
            .chain_update(inner)
            .finalize()
            .into()
    }
}
