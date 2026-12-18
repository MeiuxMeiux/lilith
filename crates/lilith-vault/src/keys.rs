//! Data key versions: random 32-byte keys, each wrapped by the master key with
//! AAD = domain tag + version. The highest version encrypts new writes.

use lilith_store::Conn;

use crate::crypto::{self, KeyBytes, KEY_LEN};
use crate::master::MasterKey;
use crate::{now_ms, Result, VaultError};

/// The highest data key version, or `None` before first boot.
pub(crate) fn current(c: &Conn<'_>) -> Result<Option<u32>> {
    let (v,) = c.one::<(Option<u32>,)>("SELECT MAX(version) FROM vault_keys", [])?;
    Ok(v)
}

/// The current version; an empty key table here means the vault was never opened.
pub(crate) fn current_required(c: &Conn<'_>) -> Result<u32> {
    current(c)?.ok_or(VaultError::UnknownKey(0))
}

/// Unwrap data key `version`. A wrong master key (or a tampered row) is
/// [`VaultError::WrongMasterKey`]; it never yields bytes.
pub(crate) fn unwrap(c: &Conn<'_>, master: &MasterKey, version: u32) -> Result<KeyBytes> {
    let row = c.opt::<(Vec<u8>, Vec<u8>)>(
        "SELECT nonce, wrapped FROM vault_keys WHERE version = ?1",
        [version],
    )?;
    let (nonce, wrapped) = row.ok_or(VaultError::UnknownKey(version))?;
    let pt = crypto::open(master.bytes(), &nonce, &wrapped, &crypto::dek_aad(version))
        .ok_or(VaultError::WrongMasterKey)?;
    let mut key = KeyBytes::new([0u8; KEY_LEN]);
    if pt.len() != KEY_LEN {
        return Err(VaultError::WrongMasterKey);
    }
    key.copy_from_slice(&pt);
    Ok(key)
}

/// Mint data key `version`, wrap it under the master key and append its row.
pub(crate) fn insert(c: &Conn<'_>, master: &MasterKey, version: u32) -> Result<()> {
    let key = crypto::new_key()?;
    let (nonce, wrapped) = crypto::seal(master.bytes(), key.as_slice(), &crypto::dek_aad(version))?;
    c.execute(
        "INSERT INTO vault_keys (version, nonce, wrapped, created_ms) VALUES (?1, ?2, ?3, ?4)",
        lilith_store::params![version, nonce, wrapped, now_ms()],
    )?;
    Ok(())
}

/// First boot: create version 1 if the table is empty. Then prove the master key opens
/// the current version (fail closed on a wrong master key).
pub(crate) fn boot(c: &Conn<'_>, master: &MasterKey) -> Result<u32> {
    let v = match current(c)? {
        Some(v) => v,
        None => {
            insert(c, master, 1)?;
            1
        }
    };
    unwrap(c, master, v)?;
    Ok(v)
}
