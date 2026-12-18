//! Local filesystem adapter: objects under a caller-given root, atomic writes
//! (temp file + rename), never deletes a directory.

mod path;
pub mod sign;

use crate::{ObjectKey, ObjectMeta, ObjectStore, Op, OpCounter, OpCounts, PutOutcome};
use crate::{Result, SigningKey, StorageError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Object store on the local filesystem.
#[derive(Debug)]
pub struct LocalStore {
    root: PathBuf,
    ops: OpCounter,
}

impl LocalStore {
    /// Use an existing directory as the root (canonicalized; never created here).
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        let shown = root.as_ref().display().to_string();
        let root = std::fs::canonicalize(root.as_ref())
            .map_err(|_| StorageError::BadRoot(shown.clone()))?;
        if !root.is_dir() {
            return Err(StorageError::BadRoot(shown));
        }
        Ok(Self {
            root,
            ops: OpCounter::default(),
        })
    }

    /// The canonical root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, key: &ObjectKey) -> Result<PathBuf> {
        path::resolve(&self.root, key)
    }
}

fn not_found(key: &ObjectKey, e: std::io::Error) -> StorageError {
    match e.kind() {
        std::io::ErrorKind::NotFound => StorageError::NotFound(key.to_string()),
        _ => e.into(),
    }
}

impl ObjectStore for LocalStore {
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome> {
        self.ops.record(Op::Put);
        let dest = self.resolve(key)?;
        let parent = dest
            .parent()
            .ok_or_else(|| StorageError::Escape(key.to_string()))?;
        std::fs::create_dir_all(parent)?;
        // Directories just created may sit beside pre-existing symlinks: re-check.
        let dest = self.resolve(key)?;
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        // Leading '.' cannot collide with a valid key segment.
        let tmp = parent.join(format!(".tmp-{}-{seq}", std::process::id()));
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let written = f.write_all(bytes).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = written.and_then(|_| std::fs::rename(&tmp, &dest)) {
            let _ = std::fs::remove_file(&tmp); // our own temp file only
            return Err(e.into());
        }
        Ok(PutOutcome::Written)
    }

    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.ops.record(Op::Get);
        let p = self.resolve(key)?;
        if p.is_dir() {
            return Err(StorageError::NotFound(key.to_string()));
        }
        std::fs::read(p).map_err(|e| not_found(key, e))
    }

    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.ops.record(Op::Head);
        match std::fs::metadata(self.resolve(key)?) {
            Ok(m) if m.is_file() => Ok(Some(ObjectMeta { size: m.len() })),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn delete(&self, key: &ObjectKey) -> Result<bool> {
        self.ops.record(Op::Delete);
        let p = self.resolve(key)?;
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.is_file() => {
                std::fs::remove_file(&p)?; // a single file; directories are never removed
                Ok(true)
            }
            Ok(_) => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    fn sign_url(&self, key: &ObjectKey, now: u64, ttl: u64, sk: &SigningKey) -> Result<String> {
        self.ops.record(Op::Sign);
        Ok(sign::sign(key, now.saturating_add(ttl), sk))
    }

    fn ops(&self) -> OpCounts {
        self.ops.snapshot()
    }
}
