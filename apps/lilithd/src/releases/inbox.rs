//! Publish reads artifacts only from `<data>/releases/inbox`: a relative path of plain
//! components (no `..`, no root, no `.`), resolved with symlinks followed, must still land
//! inside the inbox and be a regular file. The database, vault and backups are never
//! publishable even though they sit in the same data dir.

use std::path::{Component, Path, PathBuf};

/// The canonical file `rel` names inside `inbox`, or `Err("path")`.
pub fn resolve(inbox: &Path, rel: &str) -> Result<PathBuf, &'static str> {
    let p = Path::new(rel);
    let plain = p.components().all(|c| matches!(c, Component::Normal(_)));
    if rel.is_empty() || rel.len() > 512 || !plain || rel.contains('\0') {
        return Err("path");
    }
    let root = inbox.canonicalize().map_err(|_| "path")?;
    let full = root.join(p).canonicalize().map_err(|_| "path")?;
    let file = full.metadata().map(|m| m.is_file()).unwrap_or(false);
    if !full.starts_with(&root) || full == root || !file {
        return Err("path");
    }
    Ok(full)
}

/// The last component of a resolved path (the default download name).
pub fn base(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
