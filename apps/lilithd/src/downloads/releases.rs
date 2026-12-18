//! BETA-REL-01a: updater-feed releases kept in the database, per channel, as append-only
//! revisions in the settings table under `core.releases.<channel>` (no update, no delete,
//! each change one audit row). A publish revision holds the manifest and signature
//! exactly as signed (clients verify the bytes themselves). A rollback revision holds only
//! a pointer, `of`: an EARLIER publish revision to serve again. The newest revision is the
//! one served; rolling back twice walks further back; going forward = a new publish.
//! This is the one rollback log for the updater feed (the releases plugin keeps its own
//! for the human download page).

use lilith_store::{Conn, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// One revision. For a rollback, `version`/`manifest`/`sig` are the ones of `of`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rev {
    #[serde(skip)]
    pub rev: i64,
    /// The publish revision whose bytes this revision serves (its own rev for a publish).
    pub of: i64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub manifest: String,
    #[serde(default)]
    pub sig: String,
    #[serde(skip)]
    pub saved_ms: i64,
    #[serde(skip)]
    pub saved_by: String,
}

/// The settings key for a channel's releases.
pub fn key(channel: &str) -> String {
    format!("core.releases.{channel}")
}

/// Lower-case hex sha256 of the manifest bytes (what history names).
pub fn sha(text: &str) -> String {
    let d = Sha256::digest(text.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Every revision of a channel, newest first, rollbacks resolved to their publish bytes.
pub fn history(c: &Conn<'_>, channel: &str) -> Result<Vec<Rev>> {
    let rows: Vec<(i64, String, i64, String)> = c.all(
        "SELECT rev, json, saved_ms, saved_by FROM plugin_settings_revs
         WHERE plugin = ?1 ORDER BY rev DESC",
        [key(channel)],
    )?;
    let mut all: Vec<Rev> = rows
        .into_iter()
        .filter_map(|(rev, json, saved_ms, saved_by)| {
            let r: Rev = serde_json::from_str(&json).ok()?;
            Some(Rev {
                rev,
                saved_ms,
                saved_by,
                ..r
            })
        })
        .collect();
    let publishes: Vec<Rev> = all.iter().filter(|r| r.rev == r.of).cloned().collect();
    for r in all.iter_mut().filter(|r| r.rev != r.of) {
        if let Some(p) = publishes.iter().find(|p| p.rev == r.of) {
            r.version.clone_from(&p.version);
            r.manifest.clone_from(&p.manifest);
            r.sig.clone_from(&p.sig);
        }
    }
    Ok(all)
}

/// The revision the channel serves now (the newest), if any.
pub fn current(c: &Conn<'_>, channel: &str) -> Result<Option<Rev>> {
    Ok(history(c, channel)?.into_iter().next())
}

/// Append one revision and its audit row (`action`, naming `version`).
fn append(c: &Conn<'_>, channel: &str, mut body: Value, action: &str, by: &str) -> Result<()> {
    let k = key(channel);
    let (rev,): (i64,) = c.one(
        "SELECT COALESCE(MAX(rev), 0) + 1 FROM plugin_settings_revs WHERE plugin = ?1",
        [k.as_str()],
    )?;
    if body["of"].is_null() {
        body["of"] = rev.into();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    c.execute(
        "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (k.as_str(), rev, body.to_string().as_str(), now, by),
    )?;
    let version = body.get("version").cloned().unwrap_or(Value::Null);
    let data = json!({ "rev": rev, "of": body["of"], "version": version });
    crate::audit::append_on(c, by, action, &k, &data.to_string())
}

/// Publish checked manifest bytes + signature as a new revision; returns it.
pub fn publish(c: &Conn<'_>, channel: &str, m: (&str, &str, &str), by: &str) -> Result<Rev> {
    let (version, manifest, sig) = m;
    let body = json!({ "version": version, "manifest": manifest, "sig": sig });
    append(c, channel, body, "downloads.publish", by)?;
    Ok(current(c, channel)?.unwrap_or_default())
}

/// Point the channel at an EARLIER publish. `to` names one; `None` = the publish before
/// the one served now. `Ok(None)`: nothing earlier (or `to` is not an earlier publish).
pub fn rollback(c: &Conn<'_>, channel: &str, to: Option<i64>, by: &str) -> Result<Option<Rev>> {
    let all = history(c, channel)?;
    let Some(cur) = all.first() else {
        return Ok(None);
    };
    let mut earlier = all.iter().filter(|r| r.rev == r.of && r.rev < cur.of);
    let target = match to {
        Some(t) => earlier.find(|r| r.rev == t),
        None => earlier.next(),
    };
    let Some(t) = target else {
        return Ok(None);
    };
    let body = json!({ "of": t.rev, "version": t.version });
    append(c, channel, body, "downloads.rollback", by)?;
    current(c, channel)
}

/// REL-20: the publish the page offers as "previous version": the newest publish older
/// than the one served now with another version (rollback target), if any.
pub fn previous(c: &Conn<'_>, channel: &str) -> Result<Option<Rev>> {
    let all = history(c, channel)?;
    let Some(cur) = all.first() else {
        return Ok(None);
    };
    let mut older = all.iter().filter(|r| r.rev == r.of && r.rev < cur.of);
    Ok(older.find(|r| r.version != cur.version).cloned())
}
