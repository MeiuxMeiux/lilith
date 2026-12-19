//! The runner: plan pending migrations, snapshot, apply in one transaction.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use super::probe::apply;
use super::wall::Wall;
use super::{fresh, newer, snapshot, Error, Migration};

/// What [`run`] did.
#[derive(Debug, Default)]
pub struct Report {
    /// `(plugin, version)` applied by this run, in order.
    pub applied: Vec<(String, u32)>,
    /// The pre-migration snapshot; `None` when nothing was pending or no row exists yet.
    pub snapshot: Option<PathBuf>,
}

const TABLE: &str = "CREATE TABLE IF NOT EXISTS _migrations (
    plugin TEXT NOT NULL, version INTEGER NOT NULL, checksum TEXT NOT NULL,
    applied_at INTEGER NOT NULL DEFAULT (unixepoch()), PRIMARY KEY (plugin, version))";

/// Apply pending migrations to the database file at `db`, in the given order, in one
/// `BEGIN IMMEDIATE` transaction, after a snapshot. Applied ones must match by checksum.
/// A database migrated past what this build knows is refused ([`Error::Newer`]).
/// Unwalled: kernel and core migrations only.
pub fn run(db: &Path, migrations: &[Migration]) -> Result<Report, Error> {
    run_walled(db, migrations, &|_| None)
}

/// [`run`], with each migration whose owner `wall` maps to `Some(prefix)` applied under
/// the plugin migration wall for that prefix (SECURITY-REVIEW-1 P7, see `wall.rs`).
pub fn run_walled(
    db: &Path,
    migrations: &[Migration],
    wall: &dyn Fn(&str) -> Option<String>,
) -> Result<Report, Error> {
    let mut conn = Connection::open(db)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    let hook = Wall::default();
    hook.install(&mut conn)?;
    newer::refuse(&conn, migrations)?;
    if pending(&conn, migrations)?.is_empty() {
        return Ok(Report::default());
    }
    let (snap, fresh) = fresh::decide(&conn, db)?;
    let snapshot = snap.then(|| snapshot::take(&conn, db)).transpose()?;
    match &snapshot {
        Some(s) => eprintln!("lilith-store: pre-migration snapshot {}", s.display()),
        None => eprintln!("lilith-store: fresh database, no snapshot"),
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(TABLE)?;
    let mut report = Report {
        snapshot,
        ..Report::default()
    };
    for m in pending(&tx, migrations)? {
        match wall(&m.plugin) {
            None => tx.execute_batch(&m.sql)?,
            Some(prefix) => apply(&hook, &tx, m, &prefix)?,
        }
        tx.execute(
            "INSERT INTO _migrations (plugin, version, checksum) VALUES (?1, ?2, ?3)",
            params![m.plugin, m.version, m.checksum],
        )?;
        report.applied.push((m.plugin.clone(), m.version));
    }
    tx.commit()?;
    if fresh {
        fresh::record(&conn, db)?;
    }
    Ok(report)
}

/// Migrations not yet applied; refuses checksum drift, duplicates and back-filling a
/// version lower than one already applied for the same plugin.
fn pending<'m>(c: &Connection, migrations: &'m [Migration]) -> Result<Vec<&'m Migration>, Error> {
    let exists: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_migrations')",
        [],
        |r| r.get(0),
    )?;
    let mut out: Vec<&Migration> = Vec::new();
    for (i, m) in migrations.iter().enumerate() {
        let dup = migrations[..i]
            .iter()
            .any(|o| o.plugin == m.plugin && o.version >= m.version);
        if dup {
            return Err(Error::Invalid(format!(
                "{} v{} duplicate or out of order",
                m.plugin, m.version
            )));
        }
        if !exists {
            out.push(m);
            continue;
        }
        let q = "SELECT checksum FROM _migrations WHERE plugin = ?1 AND version = ?2";
        let applied: Option<String> = c
            .query_row(q, params![m.plugin, m.version], |r| r.get(0))
            .optional()?;
        match applied {
            Some(sum) if sum == m.checksum => {}
            Some(_) => {
                return Err(Error::Checksum {
                    plugin: m.plugin.clone(),
                    version: m.version,
                })
            }
            None => {
                let q = "SELECT COALESCE(MAX(version), 0) FROM _migrations WHERE plugin = ?1";
                let max: u32 = c.query_row(q, params![m.plugin], |r| r.get(0))?;
                if max > m.version {
                    return Err(Error::Invalid(format!(
                        "{} v{} is older than applied v{max}",
                        m.plugin, m.version
                    )));
                }
                out.push(m);
            }
        }
    }
    Ok(out)
}
