//! Per-bucket scoped credentials. The adapter only ever sees an access key id and a
//! derived SigV4 signing key; the secret access key stays inside lilith-vault.

use std::fmt;
use std::sync::Arc;

use lilith_vault::{SecretHandle, Vault};

use crate::{Result, SigningKey, StorageError};

/// Source of SigV4 material for one bucket.
pub trait Sigv4Source: Send + Sync + fmt::Debug {
    /// The access key id (sent in `Credential=`; not secret, but never logged here).
    fn access_key_id(&self) -> &str;
    /// The derived signing key for `date` (`YYYYMMDD`), `region`, `service`.
    fn signing_key(&self, date: &str, region: &str, service: &str) -> Result<SigningKey>;
}

/// Credentials backed by the vault: the bucket's secret access key is a vault secret
/// and only its derived per-day signing key comes out.
pub struct VaultCredentials {
    vault: Arc<Vault>,
    secret: SecretHandle,
    access_key_id: String,
}

impl VaultCredentials {
    /// Scope `secret` (a vault handle) with its `access_key_id` to one adapter.
    pub fn new(vault: Arc<Vault>, secret: SecretHandle, access_key_id: &str) -> Result<Self> {
        let ok = |b: u8| b.is_ascii_alphanumeric();
        if access_key_id.is_empty() || access_key_id.len() > 128 || !access_key_id.bytes().all(ok) {
            return Err(StorageError::BadConfig(
                "access key id must be 1..=128 [A-Za-z0-9]",
            ));
        }
        Ok(Self {
            vault,
            secret,
            access_key_id: access_key_id.to_string(),
        })
    }
}

impl fmt::Debug for VaultCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VaultCredentials({:?}, <redacted>)", self.secret.name())
    }
}

impl Sigv4Source for VaultCredentials {
    fn access_key_id(&self) -> &str {
        &self.access_key_id
    }

    fn signing_key(&self, date: &str, region: &str, service: &str) -> Result<SigningKey> {
        let k = self
            .vault
            .sigv4_signing_key(&self.secret, date, region, service)
            .map_err(|e| StorageError::Credentials {
                code: "VaultUnavailable".into(),
                fix: vault_fix(&e),
            })?;
        SigningKey::new(k.bytes().to_vec())
    }
}

fn vault_fix(e: &lilith_vault::VaultError) -> &'static str {
    match e {
        lilith_vault::VaultError::NotFound => {
            "the bucket's secret is not in the vault; add it in the admin GUI (Keys)"
        }
        lilith_vault::VaultError::WrongMasterKey | lilith_vault::VaultError::Tampered => {
            "the vault cannot open this secret; re-enter it in the admin GUI (Keys)"
        }
        _ => "the vault refused to derive a signing key; check `lilith doctor`",
    }
}
