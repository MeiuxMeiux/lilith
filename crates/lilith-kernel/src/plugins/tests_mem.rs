//! In-memory migrator for the lifecycle tests.

use lilith_store::migrate;
use lilith_store::{params, Store};

use super::{Migrator, Step};

/// Applies steps through the guarded `Store` (one statement per step), tracking them
/// in `_migrations` like the file runner. Test-only: production uses `FileMigrator`.
pub(super) struct MemMigrator(pub Store);

impl Migrator for MemMigrator {
    fn apply(&self, steps: &[Step]) -> Result<(), migrate::Error> {
        let t = "CREATE TABLE IF NOT EXISTS _migrations (plugin TEXT NOT NULL,
            version INTEGER NOT NULL, checksum TEXT NOT NULL, PRIMARY KEY (plugin, version))";
        let q = "SELECT checksum FROM _migrations WHERE plugin = ?1 AND version = ?2";
        let ins = "INSERT INTO _migrations (plugin, version, checksum) VALUES (?1, ?2, ?3)";
        let run = |c: &lilith_store::Conn<'_>| {
            c.execute(t, [])?;
            for s in steps {
                let m = &s.migration;
                let have: Option<(String,)> = c.opt(q, params![m.plugin(), m.version()])?;
                if have.is_none() {
                    c.execute(s.sql, [])?;
                    c.execute(ins, params![m.plugin(), m.version(), m.checksum()])?;
                }
            }
            Ok(())
        };
        self.0
            .write(run)
            .map_err(|e| migrate::Error::Invalid(e.to_string()))
    }
}
