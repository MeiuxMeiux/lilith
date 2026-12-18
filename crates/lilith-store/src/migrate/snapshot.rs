//! Pre-migration snapshot: SQLite online backup into a NEW file next to the database.
//! The target is created with `create_new`, so an existing file is never overwritten.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::backup::Backup;
use rusqlite::Connection;

use super::Error;

/// Back up `src` (the open database at `db`) to `<db file name>.<unix ms>[-n].snapshot`
/// in the same directory; returns the new file's path.
pub fn take(src: &Connection, db: &Path) -> Result<PathBuf, Error> {
    let target = reserve(db)?;
    let mut dst = Connection::open(&target)?;
    Backup::new(src, &mut dst)?.run_to_completion(256, Duration::from_millis(5), None)?;
    Ok(target)
}

/// Claim a fresh, empty file (an empty file is a valid empty SQLite database).
fn reserve(db: &Path) -> Result<PathBuf, Error> {
    let name = db
        .file_name()
        .ok_or_else(|| Error::Invalid(format!("not a database file: {}", db.display())))?
        .to_string_lossy()
        .into_owned();
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    for n in 0..1000u32 {
        let file = match n {
            0 => format!("{name}.{ms}.snapshot"),
            _ => format!("{name}.{ms}-{n}.snapshot"),
        };
        let path = db.with_file_name(file);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(Error::Snapshot(e)),
        }
    }
    Err(Error::Invalid("no free snapshot name".into()))
}
