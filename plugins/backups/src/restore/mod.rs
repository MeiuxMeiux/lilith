//! Restore (card O5-09): never in place. [`restore`] finds the object through the
//! database manifest (`backups_runs`, never a bucket listing), checks its sha256, opens
//! it with a host-supplied identity (from the vault; this crate reads no key file or
//! env), and writes the database into a NEW directory with create-new semantics. An
//! existing target is refused. Switching the live file is O5-09b, owner-only.

mod drill;
mod verify;

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use lilith_storage::{sha256_hex, ObjectKey, ObjectStore};
use lilith_store::{params, Store};

use crate::{seal, Error, Result};

pub use drill::{last_verified_age_ms, Drill, DrillOutcome, DRILL_ALERT_TOPIC};
pub use verify::verify;
pub(crate) use verify::{integrity, record_counts};

/// File name of the restored database inside the target directory (no extension).
pub const RESTORED_FILE: &str = "restored";

/// A restored database: which run it came from and the NEW file's path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    pub run_id: String,
    pub path: PathBuf,
}

/// Restore the `ok` run stored at `object_key` into the new directory `target_dir`
/// (its parent is created if missing; `target_dir` itself must not exist). Decryption
/// finishes in memory before any file is created, so a bad ciphertext or identity
/// leaves nothing behind. Returns the new file's path; nothing live is touched.
pub fn restore(
    store: &Store,
    objects: &dyn ObjectStore,
    object_key: &str,
    identity: &dyn age::Identity,
    target_dir: &Path,
) -> Result<Restored> {
    if fs::symlink_metadata(target_dir).is_ok() {
        return Err(exists(target_dir));
    }
    let row: Option<(String, Option<String>)> = store.read(|c| {
        c.opt(
            "SELECT id, sha256 FROM backups_runs WHERE object_key = ?1 AND status = 'ok'",
            params![object_key],
        )
    })?;
    let (run_id, sha) = row.ok_or_else(|| Error::Restore("no ok run for that key".into()))?;
    let sealed = objects.get(&ObjectKey::parse(object_key)?)?;
    if sha.as_deref() != Some(sha256_hex(&sealed).as_str()) {
        return Err(Error::Restore(
            "ciphertext sha256 differs from the run".into(),
        ));
    }
    let plain = seal::open(&sealed, identity)?;
    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(target_dir).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => exists(target_dir),
        _ => Error::Io(e),
    })?;
    let path = target_dir.join(RESTORED_FILE);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    f.write_all(&plain)?;
    f.sync_all()?;
    Ok(Restored { run_id, path })
}

fn exists(p: &Path) -> Error {
    Error::Restore(format!("target exists, refusing: {}", p.display()))
}
