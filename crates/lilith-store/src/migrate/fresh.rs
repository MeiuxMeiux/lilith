//! Whether a pre-migration snapshot is worth taking (DOGFOOD-05, DOGFOOD-08).
//!
//! A database with no user rows gets none. A database this process found empty stays
//! "fresh" for the rest of the process: later runs (plugin passes, a seed's second boot)
//! snapshot only when some table holds more rows than the last run left behind, ignoring
//! the rows a first boot writes ([`BOOT`]). Rows written only by migrations are therefore
//! never data. Another process sees the plain rule (any row = snapshot), which errs safe.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;

use super::Error;

/// Tables a first boot fills before any member exists: the owner setup link, its audit
/// row, the vault key minted for this database, and each plugin's switch and permission
/// registration (written between one plugin's migration pass and the next). A fresh vault
/// key wraps no secret yet (secrets live in `vault_secrets`, which counts), so
/// snapshotting it would only copy key material into one more file.
const BOOT: [&str; 6] = [
    "setup_links",
    "audit_log",
    "vault_keys",
    "kernel_plugins",
    "rbac_permissions",
    "rbac_default_grants",
];

/// Row counts per user table; `None` = an unreadable virtual table.
type Counts = BTreeMap<String, Option<i64>>;

/// Databases found empty by this process -> row counts after their last run.
static FRESH: Mutex<Option<HashMap<PathBuf, Counts>>> = Mutex::new(None);

fn key(db: &Path) -> PathBuf {
    db.canonicalize().unwrap_or_else(|_| db.to_path_buf())
}

/// Whether to snapshot `db` (open as `c`) before applying migrations. Returns
/// `(snapshot, fresh)`; pass `fresh` to [`record`] after the run commits.
pub(super) fn decide(c: &Connection, db: &Path) -> Result<(bool, bool), Error> {
    let now = counts(c)?;
    let mut map = FRESH.lock().unwrap_or_else(|p| p.into_inner());
    let map = map.get_or_insert_with(HashMap::new);
    let k = key(db);
    let Some(base) = map.get(&k) else {
        let any = now.values().any(|n| n.is_none_or(|n| n > 0));
        return Ok((any, !any));
    };
    let grew = now.iter().any(|(t, n)| {
        let before = base.get(t).copied().flatten().unwrap_or(0);
        !BOOT.contains(&t.as_str()) && n.is_none_or(|n| n > before)
    });
    if grew {
        map.remove(&k);
    }
    Ok((grew, !grew))
}

/// After a run on a fresh database commits: remember its row counts as the new baseline.
pub(super) fn record(c: &Connection, db: &Path) -> Result<(), Error> {
    let now = counts(c)?;
    let mut map = FRESH.lock().unwrap_or_else(|p| p.into_inner());
    map.get_or_insert_with(HashMap::new).insert(key(db), now);
    Ok(())
}

/// Row count of every user table. A virtual table is asked directly (unreadable = `None`)
/// and its shadow tables (`<name>_*`, which FTS5 fills on create) are skipped.
fn counts(c: &Connection) -> Result<Counts, Error> {
    let mut q = c.prepare(
        "SELECT name, sql LIKE 'CREATE VIRTUAL%' FROM sqlite_master WHERE type = 'table'
         AND name <> '_migrations' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
    )?;
    let tables: Vec<(String, bool)> = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let shadow = |n: &str| {
        tables
            .iter()
            .any(|(v, t)| *t && n.starts_with(&format!("{v}_")))
    };
    let mut out = Counts::new();
    for (n, virt) in tables.iter().filter(|(n, v)| *v || !shadow(n)) {
        let id = n.replace('"', "\"\"");
        let sql = format!("SELECT COUNT(*) FROM \"{id}\"");
        let got = match c.query_row(&sql, [], |r| r.get::<_, i64>(0)) {
            Ok(k) => Some(k),
            Err(_) if *virt => None,
            Err(e) => return Err(e.into()),
        };
        out.insert(n.clone(), got);
    }
    Ok(out)
}
