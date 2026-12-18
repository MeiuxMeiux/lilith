//! Narrow credential use for S3-compatible storage (card S5-02): the vault derives the
//! SigV4 signing key for one (date, region, service) and returns only that derived
//! key. The secret access key itself never leaves this crate.

use std::fmt;

use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::meta::SecretHandle;
use crate::{Result, Vault, VaultError};

/// A SigV4 signing key: HMAC chain of the secret over date/region/service. Valid for
/// one UTC day and scope only. Wiped on drop; Debug is redacted; no Clone or Display.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Sigv4Key([u8; 32]);

impl Sigv4Key {
    /// The derived key bytes (feed straight into HMAC; do not store or log them).
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for Sigv4Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sigv4Key(<redacted>)")
    }
}

impl Vault {
    /// Derive the SigV4 signing key for secret `h` on `date` (`YYYYMMDD`), `region`
    /// and `service` (`[a-z0-9-]`, 1..=32). Returns the derived key only.
    pub fn sigv4_signing_key(
        &self,
        h: &SecretHandle,
        date: &str,
        region: &str,
        service: &str,
    ) -> Result<Sigv4Key> {
        if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VaultError::Invalid("sigv4 date must be YYYYMMDD"));
        }
        if !scope_ok(region) || !scope_ok(service) {
            return Err(VaultError::Invalid(
                "sigv4 region/service must be 1..=32 of [a-z0-9-]",
            ));
        }
        self.use_secret(h, |secret| {
            let mut seed = Vec::with_capacity(4 + secret.len());
            seed.extend_from_slice(b"AWS4");
            seed.extend_from_slice(secret);
            let mut k = hmac_sha256(&seed, date.as_bytes());
            seed.zeroize();
            for part in [region.as_bytes(), service.as_bytes(), b"aws4_request"] {
                let next = hmac_sha256(&k, part);
                k.zeroize();
                k = next;
            }
            Sigv4Key(k)
        })
    }
}

fn scope_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// HMAC-SHA256 (RFC 2104) over sha2; pads are wiped before returning.
pub(crate) fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = k.map(|b| b ^ 0x36);
    let mut opad = k.map(|b| b ^ 0x5c);
    let inner = Sha256::new()
        .chain_update(ipad)
        .chain_update(msg)
        .finalize();
    let out: [u8; 32] = Sha256::new()
        .chain_update(opad)
        .chain_update(inner)
        .finalize()
        .into();
    k.zeroize();
    ipad.zeroize();
    opad.zeroize();
    out
}

#[cfg(test)]
mod tests {
    use super::hmac_sha256;
    use crate::tests::Fx;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn hmac_matches_rfc4231_case2() {
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let want = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
        assert_eq!(hex(&mac), want);
    }

    #[test]
    fn derives_only_the_scoped_key() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("storage/nocturne-media", b"nocturne-test-secret-not-real")
            .unwrap();
        let h = v.handle("storage/nocturne-media").unwrap();
        let k = v.sigv4_signing_key(&h, "20261119", "auto", "s3").unwrap();
        // Reference value computed with an independent HMAC implementation.
        let want = "0cce8b044268de76a0d8ac237cc14ed68a414690e9d7d0c3e78bd463ca461f7d";
        assert_eq!(hex(k.bytes()), want);
        assert_eq!(format!("{k:?}"), "Sigv4Key(<redacted>)");
        assert!(v.sigv4_signing_key(&h, "2026-11-19", "auto", "s3").is_err());
        assert!(v.sigv4_signing_key(&h, "20261119", "AUTO", "s3").is_err());
    }
}
