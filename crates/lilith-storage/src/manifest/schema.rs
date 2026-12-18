//! Storage tables, as additive lilith-store migrations (plugin id `storage`).
//!
//! - `storage_objects`: one row per object per bucket; the truth request paths read.
//! - `storage_reconciles`: append-only log of reconcile runs (forced runs carry the
//!   owner who forced them). No update, no delete.

use lilith_store::migrate::{self, Migration, Report};
use std::path::Path;

/// Migration plugin id.
pub const PLUGIN: &str = "storage";

const V1: &str = "
CREATE TABLE storage_objects (
    bucket TEXT NOT NULL,
    key TEXT NOT NULL,
    class TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    size INTEGER NOT NULL CHECK (size >= 0),
    created_ms INTEGER NOT NULL,
    PRIMARY KEY (bucket, key)
);
CREATE TABLE storage_reconciles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bucket TEXT NOT NULL,
    at_ms INTEGER NOT NULL,
    forced INTEGER NOT NULL CHECK (forced IN (0, 1)),
    actor TEXT,
    checked INTEGER NOT NULL,
    missing INTEGER NOT NULL,
    size_drift INTEGER NOT NULL,
    CHECK (forced = 0 OR actor IS NOT NULL)
);
CREATE INDEX storage_reconciles_bucket ON storage_reconciles (bucket, at_ms);
CREATE TRIGGER storage_reconciles_no_update BEFORE UPDATE ON storage_reconciles
BEGIN SELECT RAISE(ABORT, 'reconcile log is append-only'); END;
CREATE TRIGGER storage_reconciles_no_delete BEFORE DELETE ON storage_reconciles
BEGIN SELECT RAISE(ABORT, 'reconcile log is append-only'); END;
";

/// The storage migrations, in order. The host runs them with the rest of its plugins.
pub fn migrations() -> Vec<Migration> {
    vec![Migration::new(PLUGIN, 1, V1).expect("storage v1 migration is additive")]
}

/// Apply the storage migrations to the database file at `db` (snapshot first).
pub fn install(db: &Path) -> Result<Report, migrate::Error> {
    migrate::run(db, &migrations())
}
