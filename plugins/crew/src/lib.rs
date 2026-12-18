//! Crew (DD-10): a product-neutral staff roster for scheduled runs.
//!
//! - [`roster`]: members (optional user link), tier `adult` | `junior` (display names are
//!   settings), certs with expiry (one per kind; renewals logged).
//! - [`assign`]: crew per run with a role. A cert ending on or before the run day, or an
//!   adult missing a required kind, makes the member not assignable. Unassigning lowers
//!   the cap and flags seats over it; nothing is ever cancelled here.
//! - [`ratio`]: cap = min(seats - staff, adults x ratio + juniors x weight), 0 under the
//!   minimum adults. The host feeds [`Roster::cap`] to the runs plugin's crew port.
//! - [`edit`]: edit a member, archive (never delete; not assignable, not counted) and restore.
//! - [`rules`]: the settings as one validated document (ratio, tiers, kinds, roles).
//! - [`ready`]: the readiness check (every open upcoming run has its fit adults).
//!
//! Tables start with `crew_`, migrations are additive, routes mount under `/p/crew`.
//! Disabled means inert; nothing deletes members, certs or logs.

pub mod assign;
pub mod cert;
pub mod config;
pub mod edit;
pub mod model;
pub mod ports;
pub mod ratio;
pub mod ready;
pub mod roster;
pub mod rules;
pub mod web;
pub mod web_edit;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use assign::Left;
pub use config::Cfg;
pub use edit::{Archived, Trip};
pub use model::{unfit, Cert, Clock, Error, Member, Result, Seat};
pub use ports::{Host, NoRuns, RunRef, Runs};
pub use ratio::Rule;
pub use ready::{day_of, RunView};
pub use roster::{Roster, View};
pub use rules::Rules;

/// The plugin id (and table prefix without `_`).
pub const ID: &str = "crew";

/// The plugin. `Default` has nothing wired (manifest, migrations and `/ping` only).
#[derive(Default, Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct CrewPlugin {
    wired: Option<(Roster, Arc<dyn Host>)>,
}

impl CrewPlugin {
    pub fn new(r: Roster, host: Arc<dyn Host>) -> Self {
        Self {
            wired: Some((r, host)),
        }
    }
}

impl Plugin for CrewPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_edit.sql"),
            },
        ]
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "crew".into(),
            title: "Crew".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "crew ok" }));
        Some(match &self.wired {
            Some((c, h)) => r
                .merge(web::router(c.clone(), h.clone()))
                .merge(web_edit::router(c.clone(), h.clone())),
            None => r,
        })
    }
}
