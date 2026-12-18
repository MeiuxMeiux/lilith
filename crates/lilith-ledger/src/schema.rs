//! Ledger tables, as additive lilith-store migrations (plugin id `ledger`).
//!
//! Both tables are append-only and enforced by triggers: no row is ever deleted, a cap
//! row is never edited (a new cap is a new row), and an entry may change only while it
//! is `held` (to `committed`, `released` or `expired`), or `expired` -> `committed` when a
//! late call still spent money (truth beats the cap). Release is a status change.

use lilith_store::migrate::{self, Migration, Report};
use std::path::Path;

/// Migration plugin id.
pub const PLUGIN: &str = "ledger";

const V1: &str = "
CREATE TABLE ledger_caps (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    scope TEXT NOT NULL,
    period TEXT NOT NULL CHECK (period IN ('day', 'month')),
    cap_micros INTEGER NOT NULL CHECK (cap_micros >= 0),
    set_ms INTEGER NOT NULL,
    set_by TEXT NOT NULL
);
CREATE INDEX ledger_caps_scope ON ledger_caps (scope, period, seq);
CREATE TABLE ledger_entries (
    id TEXT PRIMARY KEY,
    scope TEXT NOT NULL,
    plugin TEXT NOT NULL,
    provider TEXT NOT NULL,
    units INTEGER NOT NULL CHECK (units >= 0),
    micros INTEGER NOT NULL CHECK (micros >= 0),
    reserved_micros INTEGER NOT NULL CHECK (reserved_micros >= 0),
    day TEXT NOT NULL,
    month TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('held', 'committed', 'released', 'expired')),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    settled_ms INTEGER
);
CREATE INDEX ledger_entries_month ON ledger_entries (scope, month, status);
CREATE INDEX ledger_entries_day ON ledger_entries (scope, day, status);
CREATE INDEX ledger_entries_held ON ledger_entries (status, expires_ms);
CREATE TRIGGER ledger_caps_no_update BEFORE UPDATE ON ledger_caps
BEGIN SELECT RAISE(ABORT, 'ledger caps are append-only'); END;
CREATE TRIGGER ledger_caps_no_delete BEFORE DELETE ON ledger_caps
BEGIN SELECT RAISE(ABORT, 'ledger caps are append-only'); END;
CREATE TRIGGER ledger_entries_no_delete BEFORE DELETE ON ledger_entries
BEGIN SELECT RAISE(ABORT, 'ledger entries are never deleted'); END;
CREATE TRIGGER ledger_entries_settle_once BEFORE UPDATE ON ledger_entries
WHEN (OLD.status <> 'held' AND NOT (OLD.status = 'expired' AND NEW.status = 'committed'))
  OR NEW.id IS NOT OLD.id OR NEW.scope IS NOT OLD.scope
  OR NEW.reserved_micros IS NOT OLD.reserved_micros OR NEW.month IS NOT OLD.month
  OR NEW.day IS NOT OLD.day OR NEW.micros > OLD.reserved_micros
BEGIN SELECT RAISE(ABORT, 'ledger entry is settled or immutable'); END;
";

/// The ledger's migrations, in order. The host runs them with the rest of its plugins.
pub fn migrations() -> Vec<Migration> {
    vec![Migration::new(PLUGIN, 1, V1).expect("ledger v1 migration is additive")]
}

/// Apply the ledger migrations to the database file at `db` (snapshot first).
pub fn install(db: &Path) -> Result<Report, migrate::Error> {
    migrate::run(db, &migrations())
}
