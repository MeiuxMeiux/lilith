//! Local storage, the default adapter: artifacts live under one root, named by their
//! sha256 (content-addressed), so the database manifest is the only index and nothing
//! ever lists the folder. Adding never replaces a stored file; nothing here deletes.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use crate::model::{is_sha, MAX_SIZE};

/// Hash verdicts already checked: sha -> (len, mtime) of the file that matched.
type Seen = Arc<Mutex<HashMap<String, (u64, SystemTime)>>>;

/// The local artifact store.
#[derive(Debug, Clone)]
pub struct LocalFiles {
    root: PathBuf,
    seen: Seen,
}

impl LocalFiles {
    /// A store under `root` (created 0700 on first add if missing).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            seen: Seen::default(),
        }
    }

    /// The path for a sha256, or `None` when `sha` is not 64 lowercase hex.
    pub fn path(&self, sha: &str) -> Option<PathBuf> {
        is_sha(sha).then(|| self.root.join(sha))
    }

    /// Copy `src` in under its sha256 and return `(sha256, size)`. Writes `<sha>.part`
    /// (create-new) then renames it into place; a file already stored is kept as is.
    pub fn add(&self, src: &Path) -> io::Result<(String, u64)> {
        let mut dir = std::fs::DirBuilder::new();
        dir.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
        dir.create(&self.root)?;
        let (sha, size) = hash_file(src)?;
        let fin = self.root.join(&sha);
        if fin.is_file() {
            return Ok((sha, size));
        }
        let part = self.root.join(format!("{sha}.part"));
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)?;
        let mut inp = std::fs::File::open(src)?;
        io::copy(&mut inp, &mut out)?;
        out.flush()?;
        out.sync_all()?;
        let (again, _) = hash_file(&part)?;
        if again != sha {
            return Err(io::Error::other("source changed while copying"));
        }
        std::fs::rename(&part, &fin)?;
        Ok((sha, size))
    }

    /// The stored file for `sha` and its length, opened and rewound, when it is a regular
    /// file within [`MAX_SIZE`] (the one limit publish also enforces) whose bytes still
    /// match their name. The hash is checked once per (len, mtime) and the verdict kept;
    /// a file whose content drifted is never returned. Callers stream it, never buffer.
    pub fn open(&self, sha: &str) -> Option<(File, u64)> {
        let p = self.path(sha)?;
        if !std::fs::symlink_metadata(&p).ok()?.is_file() {
            return None;
        }
        let mut f = File::open(&p).ok()?;
        let meta = f.metadata().ok()?;
        let (len, at) = (meta.len(), meta.modified().ok()?);
        if !meta.is_file() || len == 0 || len > MAX_SIZE {
            return None;
        }
        let known = self.seen.lock().ok()?.get(sha) == Some(&(len, at));
        if !known {
            if hash_reader(&mut f).ok()?.0 != sha {
                return None;
            }
            self.seen.lock().ok()?.insert(sha.to_string(), (len, at));
            f.rewind().ok()?;
        }
        Some((f, len))
    }

    /// The bytes stored for `sha` (via [`Self::open`]); for tests and small files only.
    pub fn read(&self, sha: &str) -> Option<Vec<u8>> {
        let (mut f, len) = self.open(sha)?;
        let mut out = Vec::with_capacity(usize::try_from(len).ok()?);
        f.read_to_end(&mut out).ok()?;
        Some(out)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `(sha256 hex, size)` of a regular file, refusing one over [`MAX_SIZE`].
pub fn hash_file(p: &Path) -> io::Result<(String, u64)> {
    let mut f = File::open(p)?;
    if !f.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    hash_reader(&mut f)
}

fn hash_reader(f: &mut File) -> io::Result<(String, u64)> {
    let (mut h, mut buf, mut n) = (Sha256::new(), vec![0u8; 64 * 1024], 0u64);
    loop {
        let k = f.read(&mut buf)?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > MAX_SIZE {
            return Err(io::Error::other("file too large"));
        }
        h.update(&buf[..k]);
    }
    Ok((hex(&h.finalize()), n))
}
