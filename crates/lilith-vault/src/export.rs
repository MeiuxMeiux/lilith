//! BETA-SEC-V7: the master key, exported for the owner and restored on a fresh data dir.
//!
//! - [`MasterKey::export`] wraps the 32 key bytes in an age file under an age scrypt
//!   recipient built from an owner-typed passphrase. The plaintext key never touches
//!   disk, a log or an error; only the age ciphertext leaves this module.
//! - [`MasterKey::restore`] opens such a file and writes `vault.master` (0600,
//!   `create_new`) into a data dir that has none: an existing key is never replaced.
//! - [`MasterKey::fingerprint`] names a key for the audit log (derived, one-way).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use age::secrecy::SecretString;
use zeroize::Zeroizing;

use crate::crypto::KEY_LEN;
use crate::{MasterKey, Result, VaultError, MASTER_FILE};

/// Shortest passphrase an export accepts (characters).
pub const MIN_PASSPHRASE: usize = 12;
/// Longest passphrase an export accepts (bytes).
pub const MAX_PASSPHRASE: usize = 1024;
/// Highest scrypt work factor a restore will run (bounds CPU and memory on a bad file).
const MAX_LOG_N: u8 = 22;

fn secret(pass: &str) -> Result<SecretString> {
    if pass.chars().count() < MIN_PASSPHRASE {
        return Err(VaultError::Invalid("passphrase shorter than 12 characters"));
    }
    if pass.len() > MAX_PASSPHRASE {
        return Err(VaultError::Invalid("passphrase longer than 1024 bytes"));
    }
    Ok(SecretString::from(pass.to_owned()))
}

impl MasterKey {
    /// The key as an age file (binary) under an age scrypt recipient for `pass`; the
    /// work factor is age's own (about one second on this machine).
    pub fn export(&self, pass: &str) -> Result<Vec<u8>> {
        self.export_at(pass, None)
    }

    /// [`MasterKey::export`] with a fixed scrypt work factor `2^log_n` (tests use a low one).
    pub fn export_at(&self, pass: &str, log_n: Option<u8>) -> Result<Vec<u8>> {
        let mut to = age::scrypt::Recipient::new(secret(pass)?);
        if let Some(n) = log_n.filter(|n| (1..64).contains(n)) {
            to.set_work_factor(n);
        }
        age::encrypt(&to, self.bytes().as_slice()).map_err(|_| VaultError::Crypto)
    }

    /// Open an exported `file` with `pass` and write it as `<data_dir>/vault.master`
    /// (0600, never over an existing file: that is an `Io` AlreadyExists error).
    pub fn restore(data_dir: &Path, file: &[u8], pass: &str) -> Result<Self> {
        let mut id = age::scrypt::Identity::new(secret(pass)?);
        id.set_max_work_factor(MAX_LOG_N);
        let plain = Zeroizing::new(
            age::decrypt(&id, file)
                .map_err(|_| VaultError::Invalid("export does not open with that passphrase"))?,
        );
        if plain.len() != KEY_LEN {
            return Err(VaultError::Invalid("export does not hold a 32-byte key"));
        }
        let mut bytes = Box::new(Zeroizing::new([0u8; KEY_LEN]));
        bytes.copy_from_slice(&plain);
        write_new(&data_dir.join(MASTER_FILE), bytes.as_slice())?;
        Ok(Self::from_boxed(bytes))
    }

    /// 16 hex chars naming this key (SHA-256 over a domain tag + key): for audit rows.
    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"lilith-vault/master-fp\0");
        h.update(self.bytes().as_slice());
        let d = h.finalize();
        d.iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

fn write_new(path: &Path, key: &[u8]) -> Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(key)?;
    f.sync_all()?;
    if let Some(dir) = path.parent() {
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    Ok(())
}
