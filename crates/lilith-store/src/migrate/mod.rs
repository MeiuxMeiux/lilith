//! Additive-only, per-plugin versioned migrations (card K1-03).
//!
//! - [`Migration::new`] lints at load time ([`lint::check`]) and records a sha256 checksum.
//! - [`run`] tracks applied migrations in `_migrations` (plugin, version, checksum); an
//!   applied migration whose SQL changed is refused. Before applying anything it backs the
//!   database up to a NEW timestamped file next to it and prints that path.
//! - [`Error::exit_code`]: destructive or tampered migrations map to exit 5 (guard).

mod fresh;
pub mod lint;
mod newer;
mod probe;
mod run;
mod snapshot;
#[cfg(test)]
mod tests_lint;
#[cfg(test)]
mod tests_newer;
#[cfg(test)]
mod tests_run;
mod vtab;
mod wall;

use sha2::{Digest, Sha256};

pub use run::{run, run_walled, Report};

/// Exit code for a guard refusal (docs/PLAN.md section 10).
pub const EXIT_GUARD: i32 = 5;

/// Migration errors; the CLI maps them with [`Error::exit_code`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{plugin} v{version} refused: {reason}")]
    Destructive {
        plugin: String,
        version: u32,
        reason: String,
    },
    #[error("{plugin} v{version} refused: checksum differs from the applied migration")]
    Checksum { plugin: String, version: u32 },
    #[error(
        "{plugin} is at v{applied} but this build knows v{known}: the database was migrated \
         by a newer Lilith. Run that version, or restore the pre-update backup into a NEW \
         file and switch to it (docs/public/UPGRADE.md)"
    )]
    Newer {
        plugin: String,
        applied: u32,
        known: u32,
    },
    #[error("invalid migration: {0}")]
    Invalid(String),
    #[error("snapshot: {0}")]
    Snapshot(#[from] std::io::Error),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl Error {
    /// Stable CLI exit code: 5 for guard refusals (incl. a newer schema), 1 otherwise.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Destructive { .. } | Error::Checksum { .. } | Error::Newer { .. } => EXIT_GUARD,
            _ => 1,
        }
    }
}

/// One plugin's migration at one version.
#[derive(Debug, Clone)]
pub struct Migration {
    plugin: String,
    version: u32,
    sql: String,
    checksum: String,
}

impl Migration {
    /// Validate and lint; plugin ids are `[a-z0-9][a-z0-9_-]*` (<= 64), versions start at 1.
    pub fn new(plugin: &str, version: u32, sql: &str) -> Result<Self, Error> {
        let mut ch = plugin.chars();
        let ok = matches!(ch.next(), Some('a'..='z' | '0'..='9'))
            && ch.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-'))
            && plugin.len() <= 64;
        if !ok || version == 0 {
            return Err(Error::Invalid(format!(
                "bad plugin id or version: {plugin} v{version}"
            )));
        }
        lint::check(sql).map_err(|reason| Error::Destructive {
            plugin: plugin.into(),
            version,
            reason,
        })?;
        let checksum = format!("{:x}", Sha256::digest(sql.as_bytes()));
        Ok(Self {
            plugin: plugin.into(),
            version,
            sql: sql.into(),
            checksum,
        })
    }

    pub fn plugin(&self) -> &str {
        &self.plugin
    }
    pub fn version(&self) -> u32 {
        self.version
    }
    /// Lowercase hex sha256 of the SQL text.
    pub fn checksum(&self) -> &str {
        &self.checksum
    }
}
