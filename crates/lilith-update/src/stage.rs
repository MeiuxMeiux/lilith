//! Staging a verified download as a NEW file, never replacing anything.
//! Bytes go to a per-attempt `.part` file, are synced, then hard-linked to the final
//! name (which fails if it exists, so nothing is replaced): a crash mid-write leaves
//! only a stray `.part`, never a partial installer under the real name that would
//! make every later stage of this version fail "exists".

use std::fs::OpenOptions;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

/// Write `bytes` to `dir/name` (creating `dir`) via a unique `.part`; returns the path.
/// An existing `dir/name` is kept untouched and the call fails `AlreadyExists`.
/// Only our own `.part` is ever removed. Check the bytes against the offer first.
pub fn stage(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let plain = !name.is_empty() && name != ".." && !name.contains(['/', '\\']);
    if !plain {
        return Err(Error::new(ErrorKind::InvalidInput, "not a plain file name"));
    }
    std::fs::create_dir_all(dir).map_err(|e| at(dir, e))?;
    let path = dir.join(name);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let part = dir.join(format!(".{name}.{nanos}.part"));
    let write = || -> Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    write().map_err(|e| at(&part, e))?;
    let linked = std::fs::hard_link(&part, &path);
    // the .part is our own just-written temp; the bytes live on under `path`
    let _ = std::fs::remove_file(&part);
    linked.map_err(|e| at(&path, e))?;
    Ok(path)
}

fn at(p: &Path, e: Error) -> Error {
    Error::new(e.kind(), format!("{}: {e}", p.display()))
}
