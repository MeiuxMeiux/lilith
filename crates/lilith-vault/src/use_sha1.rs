//! MSG-03b: HMAC-SHA1 keyed by a vault secret, grant-checked like
//! [`Vault::hmac_sha256_with`]. Only for providers that still sign with SHA-1 (Twilio's
//! `X-Twilio-Signature`); the tag comes out, the key never leaves the vault.

use sha1::{Digest, Sha1};
use zeroize::Zeroize;

use crate::use_grant::Grant;
use crate::{Result, Vault, VaultError};

impl Vault {
    /// HMAC-SHA1 of `msg` keyed by secret `name`, if `grant` allows it (else `NotFound`,
    /// the same as an absent name).
    pub fn hmac_sha1_with(&self, name: &str, grant: &dyn Grant, msg: &[u8]) -> Result<[u8; 20]> {
        if !grant.grants(name) {
            return Err(VaultError::NotFound);
        }
        let h = self.handle(name)?;
        self.use_secret(&h, |key| hmac_sha1(key, msg))
    }
}

/// HMAC-SHA1 (RFC 2104); pads are wiped before returning.
fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..20].copy_from_slice(&Sha1::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = k.map(|b| b ^ 0x36);
    let mut opad = k.map(|b| b ^ 0x5c);
    let inner = Sha1::new().chain_update(ipad).chain_update(msg).finalize();
    let out: [u8; 20] = Sha1::new()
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
    use super::hmac_sha1;
    use crate::tests::Fx;
    use crate::VaultError;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn rfc2202_vectors() {
        let jefe = hmac_sha1(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(hex(&jefe), "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79");
        // Case 6: an 80-byte key is hashed first.
        let long = hmac_sha1(
            &[0xaa; 80],
            b"Test Using Larger Than Block-Size Key - Hash Key First",
        );
        assert_eq!(hex(&long), "aa4ae5e15272d00e95705637ce8a3b55ed402112");
    }

    #[test]
    fn the_grant_is_asked_and_ungranted_looks_absent() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("sms/twilio_auth_token", b"nocturne-test-token")
            .unwrap();
        let only_sms = |n: &str| n.starts_with("sms/");
        let tag = v
            .hmac_sha1_with("sms/twilio_auth_token", &only_sms, b"m")
            .unwrap();
        assert_eq!(tag, hmac_sha1(b"nocturne-test-token", b"m"));
        let none = |_: &str| false;
        let err = v.hmac_sha1_with("sms/twilio_auth_token", &none, b"m");
        assert!(matches!(err, Err(VaultError::NotFound)));
        let gone = v.hmac_sha1_with("sms/nope", &only_sms, b"m");
        assert!(matches!(gone, Err(VaultError::NotFound)));
    }
}
