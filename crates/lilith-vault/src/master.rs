//! The master key file: 32 random bytes in `<data dir>/vault.master`, mode 0600.
//!
//! Created on first boot with `create_new` (never truncates, never overwrites). Loading
//! fails closed if the file is a symlink, is readable by group or others, or is not
//! exactly 32 bytes. The key only wraps data keys; it never touches a secret directly.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use zeroize::{ZeroizeOnDrop, Zeroizing};

use crate::crypto::{self, KEY_LEN};
use crate::{Result, VaultError};

// BETA-SEC-V7: owner export and restore of this key (age scrypt), see export.rs.
#[path = "export.rs"]
mod export;
#[cfg(test)]
#[path = "tests_export.rs"]
mod tests_export;

/// File name of the master key inside the data dir.
pub const MASTER_FILE: &str = "vault.master";

/// The master key. Wiped on drop; `Debug` prints a redaction; no Display, Clone or
/// Serialize. The bytes live in one heap `Zeroizing` filled in place (SEC-V2): no stack
/// `[u8; 32]` copies on create or load, and moving the key moves only the box.
pub struct MasterKey {
    bytes: Box<Zeroizing<[u8; KEY_LEN]>>,
}

/// The boxed `Zeroizing` wipes the bytes when the key drops.
impl ZeroizeOnDrop for MasterKey {}

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey(<redacted>)")
    }
}

impl MasterKey {
    /// Load `<data_dir>/vault.master`, creating it (0600, `create_new`) if absent.
    /// Returns the key and whether this call created the file.
    pub fn load_or_create(data_dir: &Path) -> Result<(Self, bool)> {
        let path = data_dir.join(MASTER_FILE);
        match create(&path) {
            Ok(k) => Ok((k, true)),
            // Exists (or another process won the race): load, never overwrite.
            Err(VaultError::Io(e)) if e.kind() == ErrorKind::AlreadyExists => {
                Ok((load(&path)?, false))
            }
            Err(e) => Err(e),
        }
    }

    /// Load an existing master key file; never creates one.
    pub fn load(data_dir: &Path) -> Result<Self> {
        load(&data_dir.join(MASTER_FILE))
    }

    fn from_boxed(bytes: Box<Zeroizing<[u8; KEY_LEN]>>) -> Self {
        Self { bytes }
    }

    pub(crate) fn bytes(&self) -> &[u8; KEY_LEN] {
        &self.bytes
    }

    /// Key for secret fingerprints, derived from (not equal to) the master key.
    pub(crate) fn fingerprint_key(&self) -> Zeroizing<[u8; KEY_LEN]> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"lilith-vault/fp-key\0");
        h.update(self.bytes.as_slice());
        Zeroizing::new(h.finalize().into())
    }
}

fn create(path: &Path) -> Result<MasterKey> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    let mut key = Box::new(Zeroizing::new([0u8; KEY_LEN]));
    crypto::random(key.as_mut_slice())?;
    f.write_all(key.as_slice())?;
    f.sync_all()?;
    if let Some(dir) = path.parent() {
        // Persist the directory entry too; a failure here is not fatal to the key.
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    Ok(MasterKey { bytes: key })
}

fn load(path: &Path) -> Result<MasterKey> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() {
        return Err(VaultError::MasterFile(
            file_label(path),
            "not a regular file",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(VaultError::MasterPerms(mode));
        }
    }
    let mut buf = Zeroizing::new(Vec::with_capacity(KEY_LEN + 1));
    File::open(path)?
        .take(KEY_LEN as u64 + 1)
        .read_to_end(&mut buf)?;
    if buf.len() != KEY_LEN {
        return Err(VaultError::MasterFile(file_label(path), "not 32 bytes"));
    }
    let mut bytes = Box::new(Zeroizing::new([0u8; KEY_LEN]));
    bytes.copy_from_slice(&buf);
    Ok(MasterKey { bytes })
}

/// The file name only, for error messages (no host paths in errors or logs).
fn file_label(path: &Path) -> PathBuf {
    PathBuf::from(path.file_name().unwrap_or_default())
}
