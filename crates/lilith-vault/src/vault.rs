//! `Vault`: write-only secrets. Set/replace by name, read metadata (fingerprint + last
//! four); plaintext leaves only through the crate-private [`Vault::use_secret`] closure.

use lilith_store::{Conn, Store, Ulid};

use crate::crypto::{self, secret_aad};
use crate::master::MasterKey;
use crate::meta::{check_name, SecretHandle, SecretMeta, META_COLS};
use crate::{keys, now_ms, tx, Result, VaultError};

/// Largest secret accepted, in bytes.
pub const MAX_SECRET: usize = 64 * 1024;
/// Longest secret name.
pub const MAX_NAME: usize = 128;

/// The secrets vault over one store. Holds the master key in memory (wiped on drop).
#[derive(Debug)]
pub struct Vault {
    pub(crate) store: Store,
    pub(crate) master: MasterKey,
}

impl Vault {
    /// Open (first boot mints data key v1); a wrong `master` is [`VaultError::WrongMasterKey`].
    pub fn open(store: Store, master: MasterKey) -> Result<Self> {
        tx::write(&store, |c| keys::boot(c, &master))?;
        Ok(Self { store, master })
    }

    /// Set or replace the secret `name`. Returns its metadata, never the value.
    pub fn put(&self, name: &str, plaintext: &[u8]) -> Result<SecretMeta> {
        self.put_with(name, plaintext, |_, _, _| Ok(()))
    }

    /// [`Vault::put`] + `after(conn, meta, replaced_live)` in its write; error rolls back (V4).
    pub(crate) fn put_with(
        &self,
        name: &str,
        plaintext: &[u8],
        after: impl FnOnce(&Conn<'_>, &SecretMeta, bool) -> Result<()>,
    ) -> Result<SecretMeta> {
        check_name(name)?;
        if plaintext.is_empty() || plaintext.len() > MAX_SECRET {
            return Err(VaultError::Invalid("secret must be 1..=65536 bytes"));
        }
        let fp = crypto::fingerprint(&self.master.fingerprint_key(), plaintext);
        let l4 = crypto::last4(plaintext);
        tx::write(&self.store, |c| {
            crate::sent::guard(c, name, &fp)?;
            let v = keys::current_required(c)?;
            let dek = keys::unwrap(c, &self.master, v)?;
            let q = "SELECT id, fingerprint <> '' FROM vault_secrets WHERE name = ?1";
            let (id, live) = c
                .opt::<(String, bool)>(q, [name])?
                .unwrap_or_else(|| (Ulid::new().to_string(), false));
            let (nonce, ct) = crypto::seal(&dek, plaintext, &secret_aad(&id, v))?;
            c.execute(
                "INSERT INTO vault_secrets (id, name, key_version, nonce, ciphertext,
                   fingerprint, last4, created_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
                 ON CONFLICT (id) DO UPDATE SET key_version = excluded.key_version, nonce =
                   excluded.nonce, ciphertext = excluded.ciphertext, fingerprint =
                   excluded.fingerprint, last4 = excluded.last4, updated_ms = excluded.updated_ms",
                lilith_store::params![id, name, v, nonce, ct, fp, l4, now_ms()],
            )?;
            let m = meta_by(c, "name", name)?.ok_or(VaultError::NotFound)?;
            after(c, &m, live)?;
            Ok(m)
        })
    }

    /// Metadata for `name`, if set.
    pub fn meta(&self, name: &str) -> Result<Option<SecretMeta>> {
        tx::read(&self.store, |c| meta_by(c, "name", name))
    }

    /// Metadata for every secret, by name.
    pub fn list(&self) -> Result<Vec<SecretMeta>> {
        let q = format!("SELECT {META_COLS} FROM vault_secrets ORDER BY name");
        tx::read(&self.store, |c| Ok(c.all::<SecretMeta>(&q, [])?))
    }

    /// Clear `name`: never deleted, re-sealed as empty with fingerprint/last4 "" (= cleared).
    pub fn clear(&self, name: &str) -> Result<SecretMeta> {
        self.clear_with(name, |_, _| Ok(()))
    }

    /// [`Vault::clear`], then `after` in the same write; its error rolls the clear back.
    pub(crate) fn clear_with(
        &self,
        name: &str,
        after: impl FnOnce(&Conn<'_>, &SecretMeta) -> Result<()>,
    ) -> Result<SecretMeta> {
        check_name(name)?;
        tx::write(&self.store, |c| {
            let q = "SELECT id FROM vault_secrets WHERE name = ?1";
            let (id,) = c.opt::<(String,)>(q, [name])?.ok_or(VaultError::NotFound)?;
            crate::sent::guard(c, name, "")?;
            let v = keys::current_required(c)?;
            let dek = keys::unwrap(c, &self.master, v)?;
            let (nonce, ct) = crypto::seal(&dek, b"", &secret_aad(&id, v))?;
            c.execute(
                "UPDATE vault_secrets SET key_version = ?2, nonce = ?3, ciphertext = ?4,
                   fingerprint = '', last4 = '', updated_ms = ?5 WHERE id = ?1",
                lilith_store::params![id, v, nonce, ct, now_ms()],
            )?;
            let m = meta_by(c, "name", name)?.ok_or(VaultError::NotFound)?;
            after(c, &m)?;
            Ok(m)
        })
    }

    /// A handle to `name`, or [`VaultError::NotFound`] (also for a cleared secret).
    pub fn handle(&self, name: &str) -> Result<SecretHandle> {
        let m = self.meta(name)?.ok_or(VaultError::NotFound)?;
        if m.fingerprint.is_empty() {
            return Err(VaultError::NotFound);
        }
        Ok(SecretHandle::new(m.id, m.name))
    }

    /// Run `f` over the decrypted bytes (wiped after). Callers: SigV4, the test-key probe.
    /// Tampering or a wrong key is a typed error, never garbage; cleared is `NotFound`.
    pub(crate) fn use_secret<R>(&self, h: &SecretHandle, f: impl FnOnce(&[u8]) -> R) -> Result<R> {
        let pt = tx::read(&self.store, |c| {
            let q = "SELECT key_version, nonce, ciphertext FROM vault_secrets WHERE id = ?1";
            let row = c.opt::<(u32, Vec<u8>, Vec<u8>)>(q, [h.id()])?;
            let (v, nonce, ct) = row.ok_or(VaultError::NotFound)?;
            let dek = keys::unwrap(c, &self.master, v)?;
            crypto::open(&dek, &nonce, &ct, &secret_aad(h.id(), v)).ok_or(VaultError::Tampered)
        })?;
        if pt.is_empty() {
            return Err(VaultError::NotFound);
        }
        Ok(f(&pt))
    }
}

fn meta_by(c: &Conn<'_>, col: &str, val: &str) -> Result<Option<SecretMeta>> {
    let q = format!("SELECT {META_COLS} FROM vault_secrets WHERE {col} = ?1");
    Ok(c.opt::<SecretMeta>(&q, [val])?)
}
