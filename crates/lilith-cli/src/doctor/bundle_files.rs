//! The only files `doctor bundle` may open, behind a trait so tests record every open.
//! A path is read only if it passes BOTH gates: the allowlist (the product config, or a
//! `*.log` directly inside `<data>/logs`) and the denylist (vault, key, master, secret,
//! ssh/gpg folders, database files). Symlinks are never followed.

use std::path::{Path, PathBuf};

/// Raw file access. Only [`Gate`] calls it, so tests can record every `open`.
pub trait Files {
    /// Bytes of `path` as text.
    fn open(&self, path: &Path) -> Option<String>;
    /// Entries directly inside `dir` (a listing, nothing opened).
    fn list(&self, dir: &Path) -> Vec<PathBuf>;
    /// A regular file, not a symlink (stat only).
    fn regular(&self, path: &Path) -> bool;
}

/// Path words that are never opened, whatever the allowlist says.
const DENY: &[&str] = &[
    "vault",
    "key",
    "master",
    "secret",
    ".ssh",
    ".gnupg",
    "credential",
    "token",
];
const DENY_EXT: &[&str] = &["sqlite", "sqlite3", "db", "wal", "shm", "pem", "der"];

/// The file name and its two nearest parents are matched (not the whole home path).
pub fn denied(path: &Path) -> bool {
    let words = path.components().rev().take(3).any(|c| {
        let c = c.as_os_str().to_string_lossy().to_ascii_lowercase();
        DENY.iter().any(|d| c.contains(d))
    });
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| DENY_EXT.contains(&e.as_str()));
    words || ext
}

/// The allowlist: the config file itself, or a `.log` file whose parent is `logs`.
pub fn allowed(path: &Path, config: &Path, logs: &Path) -> bool {
    let is_log = path.parent() == Some(logs) && path.extension().is_some_and(|e| e == "log");
    path == config || is_log
}

/// Both gates in front of a [`Files`].
pub struct Gate<'a> {
    pub files: &'a dyn Files,
    pub config: PathBuf,
    pub logs: PathBuf,
}

impl Gate<'_> {
    fn ok(&self, path: &Path) -> bool {
        allowed(path, &self.config, &self.logs) && !denied(path) && self.files.regular(path)
    }

    /// Text of `path` if both gates pass, else `None` (never opened).
    pub fn read(&self, path: &Path) -> Option<String> {
        self.ok(path).then(|| self.files.open(path)).flatten()
    }

    /// Gated `*.log` files in the logs dir, sorted by name.
    pub fn logs(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.files.list(&self.logs);
        v.retain(|p| self.ok(p));
        v.sort();
        v
    }
}

/// The real filesystem.
pub struct Real;

impl Files for Real {
    fn open(&self, path: &Path) -> Option<String> {
        let bytes = std::fs::read(path).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        rd.filter_map(|e| e.ok().map(|e| e.path())).collect()
    }

    fn regular(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
    }
}
