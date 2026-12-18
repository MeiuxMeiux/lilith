//! Visits (OH-02): first-party page counts, server-side, no trackers.
//!
//! - [`classify`] decides from the request head and the answer whether a page view
//!   counts (GET, HTML, 200/404, not a bot, not a prefetch); GPC/DNT views only move
//!   the day's anonymous total. The host adds the staff / preview / curtain checks.
//! - [`Counter`] takes hits off the hot path (bounded channel, drop on full) to one
//!   worker that owns the in-memory [`uniques`] (salted per UTC day, never written).
//! - [`Tally`] stores daily aggregates only (`visits_daily`, `visits_uniques`,
//!   `visits_settings`): no IP, user agent, cookie, full referrer or visitor id.
//! - [`routes`] serve summary / pages / referrers / devices behind `visits.view`;
//!   forget and retention need `visits.forget` (owner) + step-up, audited.
//!
//! Registration is compile-time. Routes mount under `/p/visits`; disabled = inert.

pub mod classify;
pub mod counter;
pub mod day;
mod keep;
pub mod layer;
pub mod routes;
pub mod tally;
pub mod uniques;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use classify::{classify, Hit};
pub use counter::Counter;
pub use layer::{Hook, Watch};
pub use routes::Host;
pub use tally::Tally;

/// Plugin id (table prefix `visits_`, permission namespace).
pub const ID: &str = "visits";

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct Visits {
    web: Option<(Tally, Arc<dyn Host>)>,
}

impl std::fmt::Debug for Visits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Visits")
    }
}

impl Visits {
    /// The plugin over the host's tally; its API routes mount.
    pub fn new(tally: Tally, host: Arc<dyn Host>) -> Self {
        Self {
            web: Some((tally, host)),
        }
    }
}

impl Plugin for Visits {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    /// OH-03: one admin panel, `li-admin-visits` (ui/admin/visits).
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "visits".into(),
            title: "Visits".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "visits ok" }));
        Some(match &self.web {
            Some((t, h)) => r.merge(routes::router(t.clone(), h.clone())),
            None => r,
        })
    }
}
