//! Data-dir layout. Creating is additive: missing dirs are made, nothing is ever removed.
//! New dirs are born 0700 (DirBuilder mode, no create-then-chmod race); an EXISTING dir is
//! never chmodded: `lilith doctor` reports a loose one and prints the chmod for the operator.

use std::{fs, io, path::Path, path::PathBuf};

/// Subdirectories of the data dir, in creation order.
pub const SUBDIRS: [&str; 5] = ["db", "logs", "backups", "media", "tmp"];

/// Paths under one product's data directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    /// The SQLite database file (WAL mode, see lilith-store).
    pub fn database(&self) -> PathBuf {
        self.root.join("db").join("lilith.sqlite")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    /// Backups and restores; a restore writes a new file here, never over the live one.
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }
    pub fn media(&self) -> PathBuf {
        self.root.join("media")
    }
    pub fn tmp(&self) -> PathBuf {
        self.root.join("tmp")
    }
    /// Create any missing layout dirs (root first, all 0700); returns the newly made ones.
    pub fn ensure(&self) -> io::Result<Vec<PathBuf>> {
        let mut made = Vec::new();
        let dirs = std::iter::once(self.root.clone()).chain(SUBDIRS.map(|d| self.root.join(d)));
        for p in dirs {
            if !p.is_dir() {
                private_dir(&p)?;
                made.push(p);
            }
        }
        Ok(made)
    }
}

/// mkdir -p with mode 0700 set at creation on unix (umask can only narrow it).
fn private_dir(p: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(p)
}

#[cfg(all(test, unix))]
#[path = "layout_tests.rs"]
mod tests;
