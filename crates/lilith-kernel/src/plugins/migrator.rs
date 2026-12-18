//! How plugin migrations reach the database. Production uses [`FileMigrator`], which is
//! `lilith_store::migrate::run_walled` (K1-03: lint, checksums, pre-migration snapshot;
//! P7: every step runs under the store authorizer armed for its plugin's prefix).

use std::path::PathBuf;

use lilith_store::migrate::{self, Migration};

/// One linted migration plus its SQL text (for migrators that apply it themselves).
#[derive(Debug, Clone)]
pub struct Step {
    pub migration: Migration,
    pub sql: &'static str,
}

impl Step {
    /// Lint (additive only) and checksum `sql` under `owner` at `version`.
    pub fn new(owner: &str, version: u32, sql: &'static str) -> Result<Self, migrate::Error> {
        let migration = Migration::new(owner, version, sql)?;
        Ok(Self { migration, sql })
    }
}

/// Applies pending steps, in order, atomically; already-applied steps are skipped and
/// must match by checksum.
pub trait Migrator: Send + Sync {
    fn apply(&self, steps: &[Step]) -> Result<(), migrate::Error>;
}

/// Runs `lilith_store::migrate::run_walled` against the database file. A plugin's step
/// is walled for the prefix `Manifest::table_prefix` gives its id (`<id, - as _>_`);
/// kernel-owned steps (`kernel-*`, e.g. `state::OWNER`) stay unwalled, which is safe
/// because sdk `valid_id` refuses a plugin id whose first segment is `kernel` (P8).
#[derive(Debug, Clone)]
pub struct FileMigrator(pub PathBuf);

impl Migrator for FileMigrator {
    fn apply(&self, steps: &[Step]) -> Result<(), migrate::Error> {
        let ms: Vec<Migration> = steps.iter().map(|s| s.migration.clone()).collect();
        let wall = |id: &str| match id.split('-').next() {
            Some("kernel") => None,
            _ => Some(format!("{}_", id.replace('-', "_"))),
        };
        migrate::run_walled(&self.0, &ms, &wall).map(|_| ())
    }
}

/// A plugin's migrations as steps from ONE call to `Plugin::migrations`: each is
/// ownership-checked (own tables only) and linted (additive only) right before use.
pub(crate) fn plugin_steps(
    m: &lilith_sdk::Manifest,
    p: &dyn lilith_sdk::Plugin,
) -> Result<Vec<Step>, super::Error> {
    let prefix = m.table_prefix();
    p.migrations()
        .into_iter()
        .map(|src| {
            let refuse = |reason: String| lilith_sdk::Error::Migration {
                plugin: m.id.clone(),
                version: src.version,
                reason,
            };
            lilith_sdk::owned::check(src.sql, &prefix).map_err(refuse)?;
            Step::new(&m.id, src.version, src.sql).map_err(|e| refuse(e.to_string()).into())
        })
        .collect()
}

#[cfg(test)]
#[path = "tests_mig_wall.rs"]
mod tests_mig_wall;

#[cfg(test)]
#[path = "tests_mig_fts.rs"]
mod tests_mig_fts;
