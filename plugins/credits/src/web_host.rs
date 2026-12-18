//! The host port for the routes: who is calling (session + CSRF from the head), live
//! RBAC, member lookup, the settings read live. Audit rows go through the store
//! handle's host sink. The plugin never reads sessions, tokens or the settings table.

use axum::http::HeaderMap;
use serde_json::Value;

use crate::model::Config;

/// The permission behind the admin routes (plugin.toml; admin, owner `*`).
pub const GRANT_PERM: &str = "credits.grant";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host services for the routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Is `id` a live member account (admin grants refuse anyone else)?
    fn is_member(&self, id: &str) -> bool;
    /// The newest saved settings JSON for the plugin, read on every request.
    fn settings(&self) -> Option<String>;
}

/// Limits from the saved settings: each known key overrides the default; anything
/// missing, negative or malformed keeps the default. Normalized (guest cap <= member).
pub fn config_from(json: Option<&str>) -> Config {
    let mut c = Config::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return c.normalized();
    };
    let get = |k: &str, d: u64| v.get(k).and_then(Value::as_u64).unwrap_or(d);
    c.daily_member = get("daily_member", c.daily_member);
    c.daily_guest = get("daily_guest", c.daily_guest);
    c.member_day_cap = get("member_day_cap", c.member_day_cap);
    c.guest_day_cap = get("guest_day_cap", c.guest_day_cap);
    c.global_day_cap = get("global_day_cap", c.global_day_cap);
    c.hold_ttl_ms = get("hold_ttl_ms", c.hold_ttl_ms);
    c.normalized()
}
