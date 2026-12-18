//! Day-of mount (DD-08W, feature `runs`): the runs plugin plus `day_router` under
//! `/p/runs/api/day`, over a [`Roster`] read from the host store. Fail-closed throughout:
//! a missing table (crew or household not compiled in, or disabled) or a broken read
//! means no role, no people and no pickup match.
//! - Permission: `runs.day.view`, live in RBAC, on top of the role below.
//! - Role: the run's `crew_assign` row of the crew member linked to the signed-in user;
//!   `supervisor` or `lead` is the supervisor view, any other role the helper view.
//! - Kid: `household_` display name, allergy flags (tags only, never the sealed notes),
//!   live contacts and active pickup persons of the dependent's guardian.
//! - Pickup code: the household service's audited, rate-limited check (feature
//!   `household`); without it every code misses.
#![cfg(feature = "runs")]

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use axum::Router;
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_kernel::config::Loaded;
use lilith_plugin_runs::web_day::day_router;
use lilith_plugin_runs::Host;
use lilith_sdk::{
    Block, CliCommand, EventHandler, JobHandler, McpTool, MigrationSrc, Panel, Plugin,
};
use lilith_store::Store;

use super::Wiring;

mod roster;
pub use roster::{roster, HostRoster};

/// Day-of host: the session (`who`) and live RBAC (`can`, for `runs.day.view`); the
/// run role comes from the [`Roster`].
struct Who(Sessions, Store);

impl Host for Who {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        Some(self.0.resolve(&self.1, token).ok()?.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<lilith_store::Ulid>() else {
            return false;
        };
        self.1
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn owns(&self, _guardian: &str, _dependent: &str) -> bool {
        false
    }
}

/// The runs plugin with the day routes merged into its `/p/runs` router.
struct Day(Arc<dyn Plugin>, Option<Router>);

impl Plugin for Day {
    fn manifest(&self) -> &'static str {
        self.0.manifest()
    }
    fn required_capabilities(&self) -> Vec<String> {
        self.0.required_capabilities()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        self.0.migrations()
    }
    fn routes(&self) -> Option<Router> {
        match (self.0.routes(), self.1.clone()) {
            (Some(r), Some(d)) => Some(r.merge(d)),
            (r, _) => r,
        }
    }
    fn panels(&self) -> Vec<Panel> {
        self.0.panels()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        self.0.settings_schema()
    }
    fn blocks(&self) -> Vec<Block> {
        self.0.blocks()
    }
    fn jobs(&self) -> Vec<JobHandler> {
        self.0.jobs()
    }
    fn events(&self) -> Vec<EventHandler> {
        self.0.events()
    }
    fn mcp_tools(&self) -> Vec<McpTool> {
        self.0.mcp_tools()
    }
    fn cli(&self) -> Vec<CliCommand> {
        self.0.cli()
    }
    fn on_enable(&self) -> Result<(), String> {
        self.0.on_enable()
    }
}

/// `runs::plugin` plus the day routes (the runs plugin alone on a wiring failure).
pub fn plugin(
    store: &Store,
    (sessions, rd): (&Sessions, &super::readiness::Readiness),
    loaded: &Loaded,
    wiring: &Wiring,
) -> Arc<dyn Plugin> {
    let host: Arc<dyn Host> = Arc::new(Who(sessions.clone(), store.clone()));
    let day = super::runs::service(store)
        .map(|r| day_router(r, host, Arc::new(roster(store, loaded, wiring))))
        .map_err(|e| tracing::error!(error = %e, "day-of wiring failed; day routes off"));
    Arc::new(Day(super::runs::plugin(store, sessions, rd), day.ok()))
}
