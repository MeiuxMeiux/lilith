//! BETA-UP-03 (U7): the `fonts` row is the serving truth. Upload = quota check, file
//! (write-once), row and hash-chained audit row in ONE write tx; a row-less file is never
//! served. Licence notes per family, insert-only (newest live). No delete path. U8: one
//! slug, one family (the file name is the slug), so a colliding family is refused.

use lilith_store::migrate::{Error as MigrateError, Migration};
use lilith_store::{Conn, Result};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::state::AppState;

/// Per-product byte quota over every stored font (sum of `fonts.size`).
pub const QUOTA: i64 = 64 * 1024 * 1024;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS fonts (
    name TEXT PRIMARY KEY,
    sha256 TEXT NOT NULL,
    family TEXT NOT NULL,
    size INTEGER NOT NULL,
    uploaded_by TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS font_licences (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    family TEXT NOT NULL,
    licence TEXT NOT NULL,
    note TEXT NOT NULL,
    by TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS font_licences_family ON font_licences (family, id);";

/// Additive: uploaded fonts (serving truth) and their licence notes by family.
pub fn migration() -> std::result::Result<Migration, MigrateError> {
    Migration::new("lilithd-fonts", 1, SCHEMA)
}

/// One accepted upload, already checked and named.
pub(crate) struct Upload<'a> {
    pub name: &'a str,
    pub sha: &'a str,
    pub family: &'a str,
    pub licence: &'a str,
    pub note: &'a str,
    pub bytes: &'a [u8],
    pub by: &'a str,
}

pub(crate) enum Stored {
    /// Row (and file) written now, or the same name was already there.
    Ok,
    /// Over [`QUOTA`]: nothing written.
    Quota { used: i64 },
    /// U8: another stored family has the same slug (`a b`, `a-b`, `A B`): nothing written.
    Taken { family: String },
}

fn now_ms() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    d.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Store `u` under `<data>/fonts` as one unit: slug check, quota, file, row. A failed write
/// rolls back; a failed commit leaves at most a row-less file (ignored).
pub(crate) fn store(st: &AppState, u: &Upload<'_>) -> Result<std::io::Result<Stored>> {
    let dir = st.data.join("fonts");
    let slug = u.name.split('.').next().unwrap_or(u.name);
    st.store.write(|c| {
        let q = "SELECT family FROM fonts WHERE family <> ?2
                 AND substr(name, 1, length(?1) + 1) = ?1 || '.' LIMIT 1";
        if let Some((family,)) = c.opt::<(String,)>(q, (slug, u.family))? {
            return Ok(Ok(Stored::Taken { family }));
        }
        let have: Option<(String,)> = c.opt("SELECT name FROM fonts WHERE name = ?1", [u.name])?;
        if have.is_none() {
            let (used,): (i64,) = c.one("SELECT COALESCE(SUM(size), 0) FROM fonts", [])?;
            let size = u.bytes.len() as i64;
            if used + size > QUOTA {
                return Ok(Ok(Stored::Quota { used }));
            }
            let made =
                std::fs::create_dir_all(&dir).and_then(|()| write_once(&dir.join(u.name), u.bytes));
            if let Err(e) = made {
                return Ok(Err(e));
            }
            c.execute(
                "INSERT INTO fonts (name, sha256, family, size, uploaded_by, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (u.name, u.sha, u.family, size, u.by, now_ms()),
            )?;
            let data = json!({ "family": u.family, "sha256": u.sha, "size": size, "file": u.name });
            crate::audit::append_on(c, u.by, "font.upload", u.family, &data.to_string())?;
        }
        licence(c, u)?;
        Ok(Ok(Stored::Ok))
    })
}

/// Record the family's licence note unless the live (newest) one already says the same.
fn licence(c: &Conn<'_>, u: &Upload<'_>) -> Result<()> {
    c.execute(
        "INSERT INTO font_licences (family, licence, note, by, created_ms)
         SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (SELECT 1 FROM font_licences
           WHERE id = (SELECT MAX(id) FROM font_licences WHERE family = ?1)
           AND licence = ?2 AND note = ?3)",
        (u.family, u.licence, u.note, u.by, now_ms()),
    )?;
    Ok(())
}

/// Create `path` with `bytes`; an existing file (same content-addressed name) is kept.
fn write_once(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    match o.write(true).create_new(true).open(path) {
        Ok(mut f) => f.write_all(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// Lowercase hex sha256 of `b`.
pub fn hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}
