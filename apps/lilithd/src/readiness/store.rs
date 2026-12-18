//! Switch state: append-only rows in `plugin_settings_revs` under `lilith.switch.<key>`
//! (`{"on": bool, "override": {by, at, reason} | null}`); the latest rev wins. No new table.
//! Every change writes its audit row in the same transaction.

use lilith_store::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::state::AppState;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Override {
    pub by: String,
    pub at: String,
    pub reason: String,
    /// The check ids that were red when the owner overrode.
    #[serde(default)]
    pub red: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub on: bool,
    #[serde(default)]
    pub r#override: Option<Override>,
}

fn plugin(key: &str) -> String {
    format!("lilith.switch.{key}")
}

/// The switch's latest state (never set = off).
pub fn get(st: &AppState, key: &str) -> Result<State> {
    get_in(&st.store, key)
}

/// `get` over a bare store (plugin wiring at boot, before the app state exists).
pub fn get_in(store: &lilith_store::Store, key: &str) -> Result<State> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    let row = store.read(|c| c.opt::<(String,)>(q, [plugin(key)]))?;
    Ok(row
        .and_then(|r| serde_json::from_str(&r.0).ok())
        .unwrap_or_default())
}

/// Is switch `key` on now? (What a plugin asks before doing the guarded thing.)
pub fn is_on(st: &AppState, key: &str) -> bool {
    get(st, key).is_ok_and(|s| s.on)
}

/// Save a new state for `key` by `by` and audit it (`readiness.override` when overridden).
pub fn set(st: &AppState, key: &str, s: &State, by: &str) -> Result<()> {
    let body = serde_json::to_string(s).unwrap_or_default();
    let now = std::time::SystemTime::now();
    let ms = now.duration_since(std::time::UNIX_EPOCH);
    let ms = ms.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let sql = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
               SELECT ?1, COALESCE(MAX(rev), 0) + 1, ?2, ?3, ?4
               FROM plugin_settings_revs WHERE plugin = ?1";
    let (action, data) = match &s.r#override {
        Some(o) => (
            "readiness.override",
            json!({ "on": s.on, "reason": o.reason, "red": o.red }),
        ),
        None => ("readiness.switch", json!({ "on": s.on })),
    };
    st.store.write(|c| {
        c.execute(sql, (plugin(key), &body, ms, by))?;
        crate::audit::append_on(c, by, action, key, &data.to_string())
    })
}

/// Now as UTC `YYYY-MM-DDTHH:MM:SSZ` (what the panel shows as the override's `at`).
pub fn stamp() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let secs = t.map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil from days (H. Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}
