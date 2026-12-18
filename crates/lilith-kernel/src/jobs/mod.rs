//! Durable job queue (card K1-04) on the `jobs` table.
//!
//! - [`Queue::enqueue`]: idempotency keys are unique per kind (partial unique index +
//!   `INSERT OR IGNORE`), so a duplicate key enqueues nothing and runs once.
//! - [`Queue::claim`]: leases one due job (`queued` and due, or `running` with an
//!   expired lease from a crashed worker), honouring per-kind concurrency limits.
//! - [`Queue::fail`]: exponential backoff with jitter ([`Backoff`]), records
//!   `last_error` and `attempts`; past `max_attempts` the job is `dead` (a status, the
//!   row is never deleted).
//! - [`Worker`]: maps kinds to handlers and runs one claimed job at a time.
//!
//! All time comes from an injectable [`Clock`]; tests never sleep.

mod backoff;
mod claim;
mod queue;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_worker;
mod types;
mod worker;

use std::fmt;
use std::path::Path;

use lilith_store::migrate::{self, Migration};

pub use crate::limits::{Clock, ManualClock, SystemClock};
pub use backoff::Backoff;
pub use queue::Queue;
pub use types::{Enqueued, Job, JobState, QueueConfig};
pub use worker::{Ran, Worker};

/// Migration owner id for the jobs table.
pub const PLUGIN: &str = "kernel-jobs";

const V1: &str = "CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    idem_key TEXT,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'done', 'dead')),
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL,
    run_at INTEGER NOT NULL,
    lease_owner TEXT,
    lease_until INTEGER,
    last_error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS jobs_idem ON jobs (kind, idem_key)
    WHERE idem_key IS NOT NULL;
CREATE INDEX IF NOT EXISTS jobs_due ON jobs (status, run_at);
CREATE INDEX IF NOT EXISTS jobs_kind_status ON jobs (kind, status);";

/// The jobs table migrations, in order (additive only).
pub fn migrations() -> Result<Vec<Migration>, Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}

/// Apply the jobs migrations to the database file at `db` (before opening the pool).
pub fn migrate(db: &Path) -> Result<(), Error> {
    migrate::run(db, &migrations()?)?;
    Ok(())
}

/// Job queue errors.
#[derive(Debug)]
pub enum Error {
    Store(lilith_store::Error),
    Migrate(migrate::Error),
    /// Bad input (empty kind, zero max attempts).
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Store(e) => write!(f, "jobs store: {e}"),
            Error::Migrate(e) => write!(f, "jobs migrate: {e}"),
            Error::Invalid(m) => write!(f, "jobs: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Error::Store(e)
    }
}

impl From<migrate::Error> for Error {
    fn from(e: migrate::Error) -> Self {
        Error::Migrate(e)
    }
}
