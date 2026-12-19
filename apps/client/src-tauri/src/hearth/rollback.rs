//! HEARTH-09c: the database side of an update. Before a swap the tray (lilithd stopped)
//! copies the database into a NEW `<db>.pre-<v>.<ms>.snapshot` and records its path in
//! the new release folder. Roll back points at the previous release; when the newer
//! release migrated the database (the old lilithd refuses that, exit 5), the snapshot is
//! restored into a NEW file and switched in, and the live file is renamed aside and kept.
//! Nothing here deletes or truncates a database (NO WIPES).

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::versions::{dir, read, write, State};

/// In the new release folder: the path of the snapshot taken before switching to it.
pub const PRE: &str = "pre-update.path";

/// What a roll back did; every path is printed to the tray log.
#[derive(Debug, PartialEq, Eq)]
pub struct Rolled {
    pub state: State,
    /// The snapshot copied back under the database's name (`None`: schema unchanged).
    pub restored: Option<PathBuf>,
    /// The newer database, renamed aside and kept (with its -wal/-shm, if any).
    pub kept: Option<PathBuf>,
}

fn ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn beside(db: &Path, tail: &str) -> PathBuf {
    let name = db.file_name().and_then(|n| n.to_str()).unwrap_or("db");
    db.with_file_name(format!("{name}.{tail}"))
}

fn sql(e: rusqlite::Error) -> Error {
    Error::other(e.to_string())
}

/// Copy `db` (lilithd stopped) into a NEW snapshot file and note it in `versions/<to>/`.
pub fn snapshot(root: &Path, db: &Path, to: &str) -> Result<PathBuf> {
    let snap = beside(db, &format!("pre-{to}.{}.snapshot", ms()));
    if snap.exists() {
        return Err(Error::new(ErrorKind::AlreadyExists, "snapshot name taken"));
    }
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(sql)?;
    let target = snap
        .to_str()
        .ok_or_else(|| Error::other("path not utf-8"))?;
    c.execute("VACUUM INTO ?1", [target]).map_err(sql)?;
    std::fs::write(dir(root, to).join(PRE), target)?;
    Ok(snap)
}

/// `(plugin, version)` rows of `_migrations`, sorted; empty without the table.
pub fn applied(db: &Path) -> Result<Vec<(String, u32)>> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(sql)?;
    let has: bool = c
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = '_migrations')",
            [],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if !has {
        return Ok(Vec::new());
    }
    let mut q = c
        .prepare("SELECT plugin, version FROM _migrations ORDER BY plugin, version")
        .map_err(sql)?;
    let rows = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(sql)?;
    rows.collect::<rusqlite::Result<_>>().map_err(sql)
}

/// Point back at the previous release (lilithd stopped). If the running release migrated
/// `db` past its pre-update snapshot, restore that snapshot into a NEW file, rename the
/// live database aside (kept) and move the new file into its place.
pub fn rollback(root: &Path, db: &Path) -> Result<Rolled> {
    let now = read(root)?.ok_or_else(|| Error::new(ErrorKind::NotFound, "no release"))?;
    let Some(prev) = now.previous.clone() else {
        return Err(Error::new(ErrorKind::NotFound, "nothing to roll back to"));
    };
    if !dir(root, &prev).is_dir() {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("{prev} folder is gone"),
        ));
    }
    let snap = std::fs::read_to_string(dir(root, &now.current).join(PRE)).ok();
    let snap = snap.map(PathBuf::from).filter(|p| p.is_file());
    let (mut restored, mut kept) = (None, None);
    if let Some(snap) = snap.filter(|s| applied(db).ok() != applied(s).ok()) {
        let stamp = ms();
        let fresh = beside(db, &format!("rollback-{prev}.{stamp}"));
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&fresh)?;
        std::io::copy(&mut std::fs::File::open(&snap)?, &mut out)?;
        out.sync_all()?;
        let aside = beside(db, &format!("after-{}.{stamp}", now.current));
        aside_new(db, &aside)?;
        for ext in ["-wal", "-shm"] {
            let side = PathBuf::from(format!("{}{ext}", db.display()));
            if side.exists() {
                aside_new(&side, &PathBuf::from(format!("{}{ext}", aside.display())))?;
            }
        }
        std::fs::rename(&fresh, db)?;
        restored = Some(snap);
        kept = Some(aside);
    }
    let state = State {
        current: prev,
        previous: Some(now.current),
    };
    write(root, &state)?;
    Ok(Rolled {
        state,
        restored,
        kept,
    })
}

/// Rename `from` to `to` only if `to` does not exist (nothing is ever overwritten).
fn aside_new(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        return Err(Error::new(
            ErrorKind::AlreadyExists,
            to.display().to_string(),
        ));
    }
    std::fs::rename(from, to)
}
