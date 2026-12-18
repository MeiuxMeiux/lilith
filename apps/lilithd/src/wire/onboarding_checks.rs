//! DS-64 checks, one per known step id, all read-only and ticked from live state.
//! `None` = unknown id, or its plugin is not built or not on (the step is skipped).
//! Plugin tables are read with plain counts: a table exists once its plugin is built and on.

use lilith_store::{Result, Ulid};
use serde_json::Value;

use crate::state::AppState;

/// Has step `id` been done? (`passkey` is the caller's own; the rest are site-wide.)
pub(super) fn done(st: &AppState, user: Ulid, id: &str) -> Option<Result<bool>> {
    match id {
        "passkey" => Some(
            st.store
                .read(|c| lilith_auth::hecate::ways_in(c, user))
                .map(|w| w.passkeys > 0),
        ),
        // A page saved from the panel (author is an account id, not import/seed/agent).
        "page" => any(st, cfg!(feature = "content"), "content", PAGE),
        "gig" => any(
            st,
            cfg!(feature = "events"),
            "events",
            "SELECT count(*) FROM events_items",
        ),
        "booking" => any(st, cfg!(feature = "intake"), "intake", BOOKING),
        "address" => any(st, cfg!(feature = "mail"), "mail", ADDRESS),
        // The site's look saved by a person (a seed or import does not count).
        "flavor" => Some(count(st, FLAVOR)),
        // Every fact held back in the content settings' `unconfirmed` list is confirmed.
        "facts" => on(st, cfg!(feature = "content"), "content")
            .then(|| unconfirmed(st).map(|u| u.is_empty())),
        _ => None,
    }
}

const PAGE: &str = "SELECT count(*) FROM content_revisions
    WHERE author NOT IN ('', 'import', 'seed') AND author NOT LIKE 'agent:%'";
const BOOKING: &str =
    "SELECT count(*) FROM intake_requests WHERE status IN ('held', 'accepted', 'declined')";
const ADDRESS: &str = "SELECT count(*) FROM mail_addresses WHERE active = 1";
const FLAVOR: &str = "SELECT count(*) FROM plugin_settings_revs
    WHERE plugin = 'lilith.skin' AND saved_by NOT IN ('', 'seed', 'import')";

fn on(st: &AppState, built: bool, plugin: &str) -> bool {
    built && st.plugins.is_enabled(plugin).unwrap_or(false)
}

fn any(st: &AppState, built: bool, plugin: &str, sql: &str) -> Option<Result<bool>> {
    on(st, built, plugin).then(|| count(st, sql))
}

/// The field paths (`contact.phone`, ...) in the latest content settings' `unconfirmed`.
fn unconfirmed(st: &AppState) -> Result<Vec<String>> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = 'content'
             ORDER BY rev DESC LIMIT 1";
    let row = st.store.read(|c| c.opt::<(String,)>(q, []))?;
    let v: Value = row
        .and_then(|r| serde_json::from_str(&r.0).ok())
        .unwrap_or_default();
    let list = v
        .get("unconfirmed")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let list = list
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty());
    Ok(list.map(str::to_string).collect())
}

/// The step's hint; an unfinished `facts` step names the facts still held back
/// ("contact.phone" reads "contact phone"), the first [`SHOWN`], then "+N more".
pub(super) fn hint(st: &AppState, id: &str, hint: String) -> String {
    let Some(list) = (id == "facts").then(|| unconfirmed(st).ok()).flatten() else {
        return hint;
    };
    if list.is_empty() {
        return hint;
    }
    let mut names: Vec<String> = list
        .iter()
        .take(SHOWN)
        .map(|p| p.replace(['.', '_'], " "))
        .collect();
    if list.len() > SHOWN {
        names.push(format!("+{} more", list.len() - SHOWN));
    }
    let sep = if hint.trim().is_empty() { "" } else { " " };
    format!("{}{sep}Unconfirmed: {}.", hint.trim(), names.join(", "))
}

const SHOWN: usize = 8;

fn count(st: &AppState, sql: &str) -> Result<bool> {
    st.store
        .read(|c| c.one::<(i64,)>(sql, []))
        .map(|(n,)| n > 0)
}
