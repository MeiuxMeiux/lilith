// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! OS keychain (Keychain / Credential Manager / Secret Service), replacing
//! Electron `safeStorage`. The app hands Core the full store in-process; the
//! page can only set, delete and test for a secret, never read one back.

use crate::AppId;

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("invalid secret name")]
    InvalidName,
    #[error("keychain error: {0}")]
    Keychain(#[from] keyring::Error),
}

/// Names are lowercase ASCII `[a-z0-9._-]`, 1..=64 chars, starting with an
/// alphanumeric, so the page cannot address another app's credentials.
pub fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// The keychain under one service name ([`AppId::keychain_service`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keychain {
    service: &'static str,
}

impl Keychain {
    pub const fn new(id: &AppId) -> Keychain {
        Keychain { service: id.keychain_service }
    }

    fn entry(&self, name: &str) -> Result<keyring::Entry, SecretError> {
        if !valid_name(name) {
            return Err(SecretError::InvalidName);
        }
        Ok(keyring::Entry::new(self.service, name)?)
    }

    pub fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        match self.entry(name)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        Ok(self.entry(name)?.set_password(value)?)
    }

    /// Deleting a secret that does not exist is not an error.
    pub fn delete(&self, name: &str) -> Result<(), SecretError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::valid_name;

    #[test]
    fn names() {
        assert!(valid_name("cloud.openai-key_1"));
        assert!(!valid_name(""));
        assert!(!valid_name(".hidden"));
        assert!(!valid_name("Upper"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(&"a".repeat(65)));
    }
}
