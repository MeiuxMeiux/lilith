//! Hash-chained, append-only audit log (card K1-07).
//!
//! Each row is `(seq, ts, actor, action, target, data, prev_hash, hash)` with
//! `hash = sha256(prev_hash || canonical row)` (see [`chain::row_hash`]); the first row
//! chains from [`GENESIS`]. [`append`] writes one row in a `BEGIN IMMEDIATE` transaction
//! (the single-writer lock, so concurrent appends cannot fork the chain) and
//! [`verify`] walks the chain and names the first bad `seq`.
//!
//! There is no update or delete API: the module exposes only [`append`], [`verify`] and
//! [`migration`], and the table's triggers refuse `UPDATE` and `DELETE` and any insert
//! that does not extend the current head.

mod chain;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_speed;
#[cfg(test)]
mod tests_tamper;

use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::{migrate, params, Store};

pub use chain::{row_hash, verify, Verdict, GENESIS};

/// Migration owner id in `_migrations`.
pub const PLUGIN: &str = "audit";

/// The table, its append-only triggers, and the head-extension check.
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS audit_log (
    seq INTEGER PRIMARY KEY CHECK (seq >= 1),
    ts INTEGER NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    target TEXT NOT NULL,
    data TEXT NOT NULL CHECK (json_valid(data)),
    prev_hash TEXT NOT NULL,
    hash TEXT NOT NULL UNIQUE
);
CREATE TRIGGER IF NOT EXISTS audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log is append-only'); END;
CREATE TRIGGER IF NOT EXISTS audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log is append-only'); END;
CREATE TRIGGER IF NOT EXISTS audit_log_extend_head BEFORE INSERT ON audit_log
WHEN NEW.seq IS NOT (SELECT COALESCE(MAX(seq), 0) + 1 FROM audit_log)
  OR NEW.prev_hash IS NOT COALESCE(
       (SELECT hash FROM audit_log ORDER BY seq DESC LIMIT 1),
       '0000000000000000000000000000000000000000000000000000000000000000')
BEGIN SELECT RAISE(ABORT, 'audit_log insert must extend the head'); END;
";

/// The additive migration that creates the audit table (run via `migrate::run`).
pub fn migration() -> Result<migrate::Migration, migrate::Error> {
    migrate::Migration::new(PLUGIN, 1, SCHEMA)
}

/// One event to record. `data` must be a JSON document (checked by the table).
#[derive(Debug, Clone, Copy)]
pub struct Event<'a> {
    pub actor: &'a str,
    pub action: &'a str,
    pub target: &'a str,
    pub data: &'a str,
}

/// A row as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub seq: i64,
    pub ts: i64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub data: String,
    pub prev_hash: String,
    pub hash: String,
}

/// Unix time in milliseconds.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Append one event at the head of the chain; returns the stored row.
pub fn append(store: &Store, ev: Event<'_>) -> lilith_store::Result<Row> {
    store.write(|c| {
        let head: Option<(i64, String)> = c.opt(
            "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1",
            [],
        )?;
        let (last, prev_hash) = head.unwrap_or_else(|| (0, GENESIS.to_string()));
        let mut row = Row {
            seq: last + 1,
            ts: now_ms(),
            actor: ev.actor.into(),
            action: ev.action.into(),
            target: ev.target.into(),
            data: ev.data.into(),
            prev_hash,
            hash: String::new(),
        };
        row.hash = row_hash(&row);
        c.execute(
            "INSERT INTO audit_log (seq, ts, actor, action, target, data, prev_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                row.seq,
                row.ts,
                row.actor,
                row.action,
                row.target,
                row.data,
                row.prev_hash,
                row.hash
            ],
        )?;
        Ok(row)
    })
}
