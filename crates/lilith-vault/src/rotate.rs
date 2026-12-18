//! Data key rotation and re-wrap. Rotation appends a new key version (old versions
//! stay, so old rows keep opening); re-wrap re-encrypts every older row under the
//! current version in place. Nothing is deleted.

use std::collections::HashMap;

use crate::crypto::{self, secret_aad, KeyBytes};
use crate::vault::Vault;
use crate::{keys, now_ms, tx, Result, VaultError};

impl Vault {
    /// The data key version new writes use.
    pub fn key_version(&self) -> Result<u32> {
        tx::read(&self.store, keys::current_required)
    }

    /// Append data key version current + 1; new writes use it from now on.
    pub fn rotate(&self) -> Result<u32> {
        tx::write(&self.store, |c| {
            let next = keys::current_required(c)?
                .checked_add(1)
                .ok_or(VaultError::Invalid("key version overflow"))?;
            keys::insert(c, &self.master, next)?;
            Ok(next)
        })
    }

    /// Re-encrypt every secret on an older data key under the current one, in one
    /// transaction. Returns how many rows moved. Any row that fails to open aborts the
    /// whole re-wrap (fail closed, nothing half-done).
    pub fn rewrap(&self) -> Result<usize> {
        tx::write(&self.store, |c| {
            let cur = keys::current_required(c)?;
            let new_key = keys::unwrap(c, &self.master, cur)?;
            let q = "SELECT id, key_version, nonce, ciphertext FROM vault_secrets
                     WHERE key_version < ?1 ORDER BY id";
            let rows = c.all::<(String, u32, Vec<u8>, Vec<u8>)>(q, [cur])?;
            let mut old: HashMap<u32, KeyBytes> = HashMap::new();
            for (id, v, nonce, ct) in &rows {
                if !old.contains_key(v) {
                    old.insert(*v, keys::unwrap(c, &self.master, *v)?);
                }
                let pt = crypto::open(&old[v], nonce, ct, &secret_aad(id, *v))
                    .ok_or(VaultError::Tampered)?;
                let (n2, ct2) = crypto::seal(&new_key, &pt, &secret_aad(id, cur))?;
                c.execute(
                    "UPDATE vault_secrets SET key_version = ?1, nonce = ?2, ciphertext = ?3,
                       updated_ms = ?4 WHERE id = ?5",
                    lilith_store::params![cur, n2, ct2, now_ms(), id],
                )?;
            }
            Ok(rows.len())
        })
    }
}
