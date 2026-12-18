//! W4-05 /.well-known/security.txt (RFC 9116). The contact comes only from the saved
//! `site` settings (`security_contact`: `mailto:` with an `@`, or `https://`); with no
//! valid contact the route is a bare 404, never a made-up address. Expires = now + 1 year.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lilith_plugin_content::discover::date;
use lilith_store::Conn;

use super::seo::reply;
use super::Site;

/// The settings row (`plugin_settings_revs.plugin`) and key the contact lives under.
pub const SETTINGS: &str = "site";
pub const CONTACT_KEY: &str = "security_contact";
const YEAR_MS: i64 = 365 * 86_400_000;

/// A usable RFC 9116 contact URI, else `None`.
pub fn contact_ok(v: &str) -> bool {
    let clean =
        !v.is_empty() && v.len() <= 256 && !v.chars().any(|c| c.is_whitespace() || c.is_control());
    let mail = v.strip_prefix("mailto:").is_some_and(|a| {
        let (user, host) = a.split_once('@').unwrap_or(("", ""));
        !user.is_empty() && host.contains('.') && !host.contains('@')
    });
    let web = v
        .strip_prefix("https://")
        .is_some_and(|h| h.len() > 3 && h.contains('.'));
    clean && (mail || web)
}

/// The latest saved `site` settings object (`{}` before the first save).
pub fn site_settings(c: &Conn<'_>) -> lilith_store::Result<serde_json::Value> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    let row: Option<(String,)> = c.opt(q, [SETTINGS])?;
    let v = row.and_then(|(j,)| serde_json::from_str(&j).ok());
    Ok(v.unwrap_or_else(|| serde_json::json!({})))
}

/// Save `v` as the NEXT `site` settings revision (insert only, never an update); the
/// new revision number. `by` is the actor (user ULID or `system:<why>`).
pub fn save(c: &Conn<'_>, v: &serde_json::Value, by: &str) -> lilith_store::Result<i64> {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT ?1, COALESCE(MAX(rev), 0) + 1, ?2, ?3, ?4
             FROM plugin_settings_revs WHERE plugin = ?1";
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    c.execute(q, lilith_store::params![SETTINGS, v.to_string(), now, by])?;
    let (rev,): (i64,) = c.one(
        "SELECT MAX(rev) FROM plugin_settings_revs WHERE plugin = ?1",
        [SETTINGS],
    )?;
    Ok(rev)
}

/// The saved contact, when present and valid.
pub fn contact(c: &Conn<'_>) -> lilith_store::Result<Option<String>> {
    let v = site_settings(c)?;
    let v = v
        .get(CONTACT_KEY)
        .and_then(|j| j.as_str())
        .map(str::to_string);
    Ok(v.filter(|v| contact_ok(v)))
}

/// The file body for `contact` at `now_ms`.
pub fn body(base: &str, contact: &str, now_ms: i64) -> String {
    format!(
        "Contact: {contact}\nExpires: {}\nCanonical: {base}/.well-known/security.txt\n\
         Preferred-Languages: en\n",
        date::rfc3339(now_ms + YEAR_MS)
    )
}

pub(super) async fn serve(State(site): State<Arc<Site>>) -> Response {
    match site.store.read(|c| Ok(contact(c))) {
        Ok(Ok(Some(v))) => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let now = i64::try_from(now).unwrap_or(0);
            reply("text/plain; charset=utf-8", body(&site.origin, &v, now))
        }
        Ok(Ok(None)) => StatusCode::NOT_FOUND.into_response(),
        Ok(Err(e)) => crate::state::internal(e),
        Err(e) => crate::state::internal(e),
    }
}
