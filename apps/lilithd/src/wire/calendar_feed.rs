//! OH-36: the host's [`FeedGate`] for the calendar plugin's `POST /p/calendar/admin/feed-token`
//! (the route lives in the plugin, so it stays out of `perms::ROUTES`, which lists the
//! non-`/p/*` routes). Identity is the session the session layer resolved; the caller must
//! hold `calendar.manage` now and be stepped up within 5 minutes. Audit rows go on the
//! host chain with empty data: the token is never written.

use axum::extract::Request;
use lilith_auth::session::Session;
use lilith_plugin_calendar::{FeedGate, Refused, MANAGE_PERM};
use lilith_store::Store;

/// Session + RBAC + audit over the host store.
#[derive(Debug, Clone)]
pub struct HostGate(pub Store);

impl FeedGate for HostGate {
    fn manager(&self, req: &Request) -> Result<String, Refused> {
        let user = self.viewer(req)?;
        let s = req.extensions().get::<Session>().ok_or(Refused::SignIn)?;
        match s.stepped_up() {
            true => Ok(user),
            false => Err(Refused::StepUp),
        }
    }

    fn viewer(&self, req: &Request) -> Result<String, Refused> {
        let s = req.extensions().get::<Session>().ok_or(Refused::SignIn)?;
        let ok = self
            .0
            .read(|c| Ok(crate::perms::allowed(c, s.user, MANAGE_PERM)));
        match ok {
            Ok(Ok(true)) => {}
            Ok(Ok(false)) => return Err(Refused::Forbidden),
            _ => return Err(Refused::Broken),
        }
        Ok(s.user.to_string())
    }

    fn audit(&self, actor: &str, action: &str) -> Result<(), String> {
        let row = |c: &lilith_store::Conn<'_>| {
            let target = action.rsplit_once('.').map_or(action, |p| p.0);
            crate::audit::append_on(c, actor, action, target, "{}")
        };
        self.0.write(row).map_err(|e| e.to_string())
    }
}

/// The site origin for absolute feed URLs (`localhost` = plain http).
pub fn base(domain: &str) -> String {
    match domain {
        "localhost" | "" => "http://localhost".into(),
        d => format!("https://{d}"),
    }
}

/// Intake's outside busy time: does `[start, end)` overlap the imported calendar (start
/// and end only)? A store error or a bad span reads as free: a sync is never a gate.
pub fn busy(store: &Store, start_ms: i64, end_ms: i64) -> bool {
    use lilith_plugin_calendar::{Calendar, Span};
    let cal = Calendar::new(
        store.clone(),
        std::sync::Arc::new(crate::wire::now_ms),
        "",
        "",
    );
    let span = Span::new(start_ms, end_ms).ok();
    span.and_then(|s| cal.busy_in(s).ok())
        .is_some_and(|v| !v.is_empty())
}

/// The owner's zone for floating import times: intake's `tz` setting, else UTC.
pub fn owner_zone(store: &Store) -> lilith_plugin_calendar::TimeZone {
    let q =
        "SELECT json FROM plugin_settings_revs WHERE plugin = 'intake' ORDER BY rev DESC LIMIT 1";
    let json = store.read(|c| c.opt::<(String,)>(q, [])).ok().flatten();
    let v: serde_json::Value = json
        .and_then(|j| serde_json::from_str(&j.0).ok())
        .unwrap_or_default();
    lilith_plugin_calendar::zone(v["tz"].as_str().unwrap_or(""))
}
