//! HEARTH-09: an older binary refuses a database a newer one has migrated. Migrations are
//! additive, so an old build would otherwise boot over tables it does not know and write
//! rows a later version may not expect. Checked per plugin this call names; rows of other
//! plugins are someone else's run (each caller passes whole plugin sets).

use std::collections::BTreeMap;

use rusqlite::{params, Connection};

use super::{Error, Migration};

/// Refuse when `_migrations` holds a version above the highest this build knows for any
/// plugin in `migrations`. A database with no `_migrations` table passes.
pub(super) fn refuse(c: &Connection, migrations: &[Migration]) -> Result<(), Error> {
    let exists: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_migrations')",
        [],
        |r| r.get(0),
    )?;
    if !exists {
        return Ok(());
    }
    let mut known: BTreeMap<&str, u32> = BTreeMap::new();
    for m in migrations {
        let v = known.entry(m.plugin.as_str()).or_insert(0);
        *v = (*v).max(m.version);
    }
    let q = "SELECT COALESCE(MAX(version), 0) FROM _migrations WHERE plugin = ?1";
    for (plugin, known) in known {
        let applied: u32 = c.query_row(q, params![plugin], |r| r.get(0))?;
        if applied > known {
            return Err(Error::Newer {
                plugin: plugin.to_string(),
                applied,
                known,
            });
        }
    }
    Ok(())
}
