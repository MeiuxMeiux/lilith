//! Settings revisions: one additive table; the newest row per plugin is live. Rows are
//! only ever inserted (no update, no delete).

use lilith_store::migrate::{Error as MigrateError, Migration};
use lilith_store::{Conn, Result};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS plugin_settings_revs (
    plugin TEXT NOT NULL,
    rev INTEGER NOT NULL,
    json TEXT NOT NULL,
    saved_ms INTEGER NOT NULL,
    saved_by TEXT NOT NULL,
    PRIMARY KEY (plugin, rev)
);";

/// Additive: one table of settings revisions (the latest row per plugin is live).
pub fn migration() -> std::result::Result<Migration, MigrateError> {
    Migration::new("lilithd-settings", 1, SCHEMA)
}

/// The newest saved settings JSON of `plugin`, if any.
pub fn latest(c: &Conn<'_>, plugin: &str) -> Result<Option<(String,)>> {
    c.opt(
        "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1",
        [plugin],
    )
}

/// Save `json` as the next revision of `plugin`; returns the new revision number.
pub fn insert(c: &Conn<'_>, plugin: &str, json: &str, by: &str) -> Result<i64> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let (rev,): (i64,) = c.one(
        "SELECT COALESCE(MAX(rev), 0) + 1 FROM plugin_settings_revs WHERE plugin = ?1",
        [plugin],
    )?;
    c.execute(
        "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (plugin, rev, json, now, by),
    )?;
    Ok(rev)
}
