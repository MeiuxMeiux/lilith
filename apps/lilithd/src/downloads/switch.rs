//! W6-02b rollout switch: off until an admin turns it on. Stored as append-only revisions
//! in the settings table under [`KEY`] (no update, no delete), each flip one audit row.

use lilith_store::{Conn, Result};

/// The settings-revisions row key for the switch (not a plugin id).
pub const KEY: &str = "core.downloads";

/// Whether the rollout is on: the newest revision says so; no row = off.
pub fn is_on(c: &Conn<'_>) -> Result<bool> {
    let row: Option<(String,)> = c.opt(
        "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1",
        [KEY],
    )?;
    Ok(row
        .and_then(|r| serde_json::from_str::<serde_json::Value>(&r.0).ok())
        .and_then(|v| v["rollout"].as_bool())
        .unwrap_or(false))
}

/// Save the switch as a new revision and audit it on the same connection.
pub fn set(c: &Conn<'_>, on: bool, by: &str) -> Result<i64> {
    let was = is_on(c)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let (rev,): (i64,) = c.one(
        "SELECT COALESCE(MAX(rev), 0) + 1 FROM plugin_settings_revs WHERE plugin = ?1",
        [KEY],
    )?;
    let json = serde_json::json!({ "rollout": on }).to_string();
    c.execute(
        "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (KEY, rev, json.as_str(), now, by),
    )?;
    let data = serde_json::json!({ "rev": rev, "old": was, "new": on }).to_string();
    crate::audit::append_on(c, by, "downloads.rollout", KEY, &data)?;
    Ok(rev)
}
