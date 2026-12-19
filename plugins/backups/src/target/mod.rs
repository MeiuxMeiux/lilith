//! Where backups go (HEARTH-08): the host's backups bucket (default) or a local folder
//! the owner picked after a step-up (a USB disk, a second disk, a synced folder). Same
//! seal, same `backups_runs` rows, same drill; only the place the sealed object lands
//! changes. Targets are append-only rows (newest wins); [`Routed`] records where each
//! object went before writing it, so restores keep finding old runs after a change.

mod routed;

use std::path::{Path, PathBuf};

use lilith_storage::LocalStore;
use lilith_store::{params, Conn, Store, Ulid};

use crate::{Error, Result};

pub use routed::Routed;

/// Sealed objects go under `<folder>/lilith-backups/` (made if missing, never removed).
pub const SUBDIR: &str = "lilith-backups";

/// One backup target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The host's backups bucket.
    Bucket,
    /// A local directory (canonical `<folder>/lilith-backups`).
    Folder(PathBuf),
}

impl Target {
    pub(crate) fn from_row(kind: &str, path: &str) -> Self {
        match kind {
            "folder" => Self::Folder(PathBuf::from(path)),
            _ => Self::Bucket,
        }
    }

    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Bucket => "bucket",
            Self::Folder(_) => "folder",
        }
    }

    /// The folder as text (empty for the bucket).
    pub fn path(&self) -> String {
        match self {
            Self::Bucket => String::new(),
            Self::Folder(p) => p.display().to_string(),
        }
    }
}

/// The current target (no row yet = the bucket).
pub fn current(store: &Store) -> Result<Target> {
    let row: Option<(String, String)> = store.read(|c| {
        c.opt(
            "SELECT kind, path FROM backups_targets ORDER BY at DESC, id DESC LIMIT 1",
            [],
        )
    })?;
    Ok(row.map_or(Target::Bucket, |(k, p)| Target::from_row(&k, &p)))
}

/// Check `folder` and make `<folder>/lilith-backups`: the path must be absolute, an
/// existing directory, and not inside the live database's directory (a copy beside the
/// original is no backup). Returns the folder target with its canonical path.
pub fn folder(folder: &str, live_db: &Path) -> Result<Target> {
    let given = Path::new(folder.trim());
    if !given.is_absolute() {
        return Err(Error::Config("folder must be an absolute path"));
    }
    let root = std::fs::canonicalize(given)
        .ok()
        .filter(|p| p.is_dir())
        .ok_or(Error::Config("folder is not an existing directory"))?;
    let db_dir = live_db.parent().and_then(|d| std::fs::canonicalize(d).ok());
    if db_dir.is_some_and(|d| root.starts_with(d)) {
        return Err(Error::Config(
            "folder is inside the live database's directory",
        ));
    }
    let dir = root.join(SUBDIR);
    std::fs::create_dir_all(&dir)?;
    let store = LocalStore::new(&dir)?;
    Ok(Target::Folder(store.root().to_path_buf()))
}

/// Make `target` current; `audit` runs on the same transaction.
pub fn put(
    store: &Store,
    actor: &str,
    at_ms: i64,
    target: &Target,
    audit: impl FnOnce(&Conn<'_>) -> lilith_store::Result<()>,
) -> Result<()> {
    let id = Ulid::new().to_string();
    store.write(|c| {
        c.execute(
            "INSERT INTO backups_targets (id, at, actor, kind, path) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, at_ms, actor, target.kind(), target.path()],
        )?;
        audit(c)
    })?;
    Ok(())
}
