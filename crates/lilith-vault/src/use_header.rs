//! Narrow credential use for outbound HTTP (cards V2-07b, V2-07d): the kernel's egress adapter
//! swaps a `lilith-secret-ref:<name>` header marker for the secret, after checking the
//! calling plugin's grant (public entry: [`Vault::header_for`], `use_grant.rs`; these two
//! are crate-private, SEC-V3). The vault hands back a [`HeaderSecret`]: zeroized on drop,
//! redacted `Debug`, no Clone/Display, and only values that are safe as one header
//! (visible ASCII, space, tab; no CR/LF injection).

use std::fmt;

use zeroize::Zeroizing;

use crate::meta::SecretHandle;
use crate::{Result, Vault, VaultError};

/// One secret header value. Read it with [`HeaderSecret::expose`] at the last moment
/// before the request leaves; never store, log, audit or record it.
pub struct HeaderSecret(Zeroizing<String>);

impl HeaderSecret {
    /// The plaintext value for exactly one outbound header.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for HeaderSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HeaderSecret(<redacted>)")
    }
}

impl Vault {
    /// The secret behind `h` as one HTTP header value. Unknown or cleared secrets are
    /// `NotFound`; bytes that are not a safe header value are `Invalid` (never echoed).
    pub(crate) fn header_value(&self, h: &SecretHandle) -> Result<HeaderSecret> {
        self.use_secret(h, |b| {
            let ok = b.iter().all(|&c| c == b'\t' || (0x20..=0x7e).contains(&c));
            if !ok {
                return Err(VaultError::Invalid("secret is not a valid header value"));
            }
            let s = std::str::from_utf8(b).map_err(|_| VaultError::Invalid("not utf-8"))?;
            Ok(HeaderSecret(Zeroizing::new(s.to_string())))
        })?
    }

    /// The raw token behind `h` for a `Bearer <token>` header (V2-07d): a header value
    /// with no space or tab, so a stored `Bearer ...` is `Invalid`, never doubled.
    pub(crate) fn bearer_token(&self, h: &SecretHandle) -> Result<HeaderSecret> {
        let s = self.header_value(h)?;
        if s.0.is_empty() || s.0.contains([' ', '\t']) {
            return Err(VaultError::Invalid("store the raw token, not a scheme"));
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::Fx;
    use crate::VaultError;

    const FAKE: &str = "nocturne-fake-header-token-77c1";

    #[test]
    fn granted_value_comes_back_redacted_in_debug() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("mail/token", FAKE.as_bytes()).unwrap();
        let h = v.handle("mail/token").unwrap();
        let s = v.header_value(&h).unwrap();
        assert_eq!(s.expose(), FAKE);
        assert_eq!(format!("{s:?}"), "HeaderSecret(<redacted>)");
    }

    #[test]
    fn header_injection_is_refused_without_echo() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("mail/bad", b"nocturne-fake\r\nX-Evil: 1").unwrap();
        let h = v.handle("mail/bad").unwrap();
        let err = v.header_value(&h).unwrap_err();
        assert!(matches!(err, VaultError::Invalid(_)), "{err}");
        assert!(!format!("{err} {err:?}").contains("nocturne-fake"));
    }

    #[test]
    fn bearer_token_is_the_raw_key_only() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("or/key", FAKE.as_bytes()).unwrap();
        v.put("or/full", format!("Bearer {FAKE}").as_bytes())
            .unwrap();
        let ok = v.bearer_token(&v.handle("or/key").unwrap()).unwrap();
        assert_eq!(ok.expose(), FAKE);
        let err = v.bearer_token(&v.handle("or/full").unwrap()).unwrap_err();
        assert!(matches!(err, VaultError::Invalid(_)), "{err}");
        assert!(!format!("{err} {err:?}").contains("77c1"));
    }

    #[test]
    fn cleared_secret_is_not_found() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("mail/token", FAKE.as_bytes()).unwrap();
        let h = v.handle("mail/token").unwrap();
        v.clear("mail/token").unwrap();
        assert!(matches!(v.header_value(&h), Err(VaultError::NotFound)));
    }
}
