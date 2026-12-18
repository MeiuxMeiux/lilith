//! Resolve a key under the root, refusing anything that escapes it via symlinks.

use crate::{ObjectKey, Result, StorageError};
use std::path::{Path, PathBuf};

/// Join `key` onto the canonical `root`. Every existing component is checked:
/// a symlink is allowed only if its canonical target stays inside `root`.
pub(crate) fn resolve(root: &Path, key: &ObjectKey) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    for seg in key.segments() {
        path.push(seg);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let target = std::fs::canonicalize(&path)
                    .map_err(|_| StorageError::Escape(key.to_string()))?;
                if !target.starts_with(root) {
                    return Err(StorageError::Escape(key.to_string()));
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    // The walk may stop at the first missing segment; return the full join.
    Ok(key.segments().fold(root.to_path_buf(), |p, s| p.join(s)))
}
