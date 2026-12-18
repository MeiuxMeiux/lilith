//! The dev data dir guard: refuse anything that is, holds, or sits inside a production
//! data dir. Runs before anything is created; it only stats.

use crate::contract::{Exit, Fail};
use std::path::{Component, Path, PathBuf};

/// A file with this name marks a production data dir; dev refuses it and its subtree.
pub const MARKER: &str = ".lilith-production";

/// Absolute, `.`/`..` resolved lexically, symlinks resolved where the path exists.
pub fn normalize(p: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(p) {
        return c;
    }
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    // Resolve the longest existing ancestor so a symlinked parent still compares equal.
    let mut tail = Vec::new();
    let mut head = out.clone();
    while !head.exists() {
        match (head.file_name().map(|n| n.to_os_string()), head.parent()) {
            (Some(n), Some(parent)) => {
                tail.push(n);
                head = parent.to_path_buf();
            }
            _ => return out,
        }
    }
    let mut real = std::fs::canonicalize(&head).unwrap_or(head);
    real.extend(tail.iter().rev());
    real
}

fn refuse(msg: String) -> Fail {
    Fail::new(Exit::Guard, msg).instruct("pick another --dir; dev never runs on production data")
}

/// `Ok` when `dev` is safe to use as a dev data dir given the configured `prod` dir.
pub fn check(dev: &Path, prod: Option<&Path>) -> Result<(), Fail> {
    let dev = normalize(dev);
    for dir in dev.ancestors() {
        if std::fs::symlink_metadata(dir.join(MARKER)).is_ok() {
            return Err(refuse(format!(
                "{} holds {MARKER}: it is a production data dir",
                dir.display()
            )));
        }
    }
    if let Some(prod) = prod.map(normalize) {
        if dev.starts_with(&prod) || prod.starts_with(&dev) {
            return Err(refuse(format!(
                "{} overlaps the configured production data dir {}",
                dev.display(),
                prod.display()
            )));
        }
    }
    Ok(())
}
