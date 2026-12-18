//! Row counts and integrity: counts are taken from the snapshot file at backup time and
//! stored in `backups_run_counts`; a restored file must pass `PRAGMA integrity_check`
//! and match those counts table for table.

use std::path::Path;

use lilith_store::{params, Store};
use rusqlite::{Connection, OpenFlags};

use crate::{Error, Result};

/// `(table, rows)` for every user table in the database at `path`, sorted by name.
pub(crate) fn table_counts(path: &Path) -> Result<Vec<(String, i64)>> {
    let c = open_ro(path)?;
    let names: Vec<String> = c
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table'
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let quoted = name.replace('"', "\"\"");
        let n: i64 = c.query_row(&format!("SELECT COUNT(*) FROM \"{quoted}\""), [], |r| {
            r.get(0)
        })?;
        out.push((name, n));
    }
    Ok(out)
}

/// Record the snapshot's counts for `run_id`. Called by the runner before upload, so
/// an `ok` row always has counts.
pub(crate) fn record_counts(store: &Store, run_id: &str, snapshot: &Path) -> Result<()> {
    let counts = table_counts(snapshot)?;
    store.write(|c| {
        for (tbl, rows) in &counts {
            c.execute(
                "INSERT INTO backups_run_counts (run_id, tbl, rows) VALUES (?1, ?2, ?3)",
                params![run_id, tbl, rows],
            )?;
        }
        Ok(())
    })?;
    Ok(())
}

/// Counts recorded for `run_id`, sorted by table name.
pub(crate) fn recorded_counts(store: &Store, run_id: &str) -> Result<Vec<(String, i64)>> {
    Ok(store.read(|c| {
        c.all(
            "SELECT tbl, rows FROM backups_run_counts WHERE run_id = ?1 ORDER BY tbl",
            params![run_id],
        )
    })?)
}

/// `integrity_check` is `ok` and the counts equal those recorded for `run_id`.
pub fn verify(store: &Store, run_id: &str, restored: &Path) -> Result<()> {
    integrity(restored)?;
    let want = recorded_counts(store, run_id)?;
    if want.is_empty() {
        return Err(Error::Restore("no row counts recorded for the run".into()));
    }
    let got = table_counts(restored)?;
    if got != want {
        let diff: Vec<String> = want
            .iter()
            .filter(|w| !got.contains(w))
            .map(|(t, n)| format!("{t}: want {n}"))
            .collect();
        let diff = if diff.is_empty() {
            "extra tables".into()
        } else {
            diff.join(", ")
        };
        return Err(Error::Restore(format!("row counts differ ({diff})")));
    }
    Ok(())
}

/// `PRAGMA integrity_check` on the file at `path` (opened read-only) is `ok`.
pub(crate) fn integrity(path: &Path) -> Result<()> {
    let check: String = open_ro(path)?.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(Error::Restore(format!("integrity_check: {check}")));
    }
    Ok(())
}

fn open_ro(path: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Ok(Connection::open_with_flags(path, flags)?)
}
