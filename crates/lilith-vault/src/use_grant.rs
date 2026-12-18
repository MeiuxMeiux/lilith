//! Grant-checked secret use (SEC-V3). The only public ways a secret is used: by name,
//! with a [`Grant`] the vault asks first. An ungranted name looks exactly like an absent
//! one (`NotFound`), so a caller learns nothing about secrets outside its grant.
//! - [`Vault::header_for`] / [`Vault::bearer_for`]: one zeroized [`HeaderSecret`] for the
//!   kernel's egress swap (the plugin's manifest `secrets = [..]` is the grant).
//! - [`Vault::hmac_sha256_with`]: a tag over `msg`; the key never leaves the vault.

use std::collections::BTreeSet;

use crate::use_header::HeaderSecret;
use crate::use_sigv4::hmac_sha256;
use crate::{Result, Vault, VaultError};

/// Which secret names a caller may use. The vault asks before it opens anything.
pub trait Grant {
    /// May the holder use secret `name`?
    fn grants(&self, name: &str) -> bool;
}

/// A plugin's declared secret names.
impl Grant for BTreeSet<String> {
    fn grants(&self, name: &str) -> bool {
        self.contains(name)
    }
}

/// A rule over names (e.g. "only `sms/...`").
impl<F: Fn(&str) -> bool> Grant for F {
    fn grants(&self, name: &str) -> bool {
        self(name)
    }
}

impl Vault {
    fn granted(&self, name: &str, grant: &dyn Grant) -> Result<crate::SecretHandle> {
        if !grant.grants(name) {
            return Err(VaultError::NotFound);
        }
        self.handle(name)
    }

    /// Secret `name` as one HTTP header value, if `grant` allows it.
    pub fn header_for(&self, name: &str, grant: &dyn Grant) -> Result<HeaderSecret> {
        self.header_value(&self.granted(name, grant)?)
    }

    /// Secret `name` as a raw `Bearer` token, if `grant` allows it.
    pub fn bearer_for(&self, name: &str, grant: &dyn Grant) -> Result<HeaderSecret> {
        self.bearer_token(&self.granted(name, grant)?)
    }

    /// HMAC-SHA256 of `msg` keyed by secret `name`, if `grant` allows it. Only the tag
    /// comes out (a MAC, not a value: safe to compare and to drop).
    pub fn hmac_sha256_with(&self, name: &str, grant: &dyn Grant, msg: &[u8]) -> Result<[u8; 32]> {
        let h = self.granted(name, grant)?;
        self.use_secret(&h, |key| hmac_sha256(key, msg))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::tests::Fx;
    use crate::use_sigv4::hmac_sha256;
    use crate::VaultError;

    fn fake() -> Vec<u8> {
        let mut b = vec![0u8; 24];
        crate::crypto::random(&mut b).unwrap();
        b.iter().map(|x| b'a' + x % 26).collect()
    }

    #[test]
    fn hmac_matches_and_ungranted_looks_absent() {
        let fx = Fx::new();
        let v = fx.vault();
        let key = fake();
        v.put("sms/hook", &key).unwrap();
        let only_sms = |n: &str| n.starts_with("sms/");
        let tag = v.hmac_sha256_with("sms/hook", &only_sms, b"msg").unwrap();
        assert_eq!(tag, hmac_sha256(&key, b"msg"));
        let none = |_: &str| false;
        let err = v.hmac_sha256_with("sms/hook", &none, b"msg").unwrap_err();
        assert!(matches!(err, VaultError::NotFound), "{err}");
        let gone = v.hmac_sha256_with("sms/nope", &only_sms, b"m").unwrap_err();
        assert!(matches!(gone, VaultError::NotFound), "{gone}");
    }

    #[test]
    fn header_and_bearer_need_the_grant() {
        let fx = Fx::new();
        let v = fx.vault();
        let key = fake();
        v.put("mail/token", &key).unwrap();
        let set: BTreeSet<String> = ["mail/token".to_string()].into();
        let s = v.header_for("mail/token", &set).unwrap();
        assert_eq!(s.expose().as_bytes(), key.as_slice());
        assert!(v.bearer_for("mail/token", &set).is_ok());
        let other: BTreeSet<String> = ["mail/other".to_string()].into();
        assert!(matches!(
            v.header_for("mail/token", &other),
            Err(VaultError::NotFound)
        ));
        assert!(matches!(
            v.bearer_for("mail/token", &other),
            Err(VaultError::NotFound)
        ));
    }
}
