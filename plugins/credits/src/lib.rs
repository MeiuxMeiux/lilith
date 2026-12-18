//! Credits (W5-05a, library half): integer credit units per member or guest. Credits
//! are not money and live apart from the cost ledger (`lilith-ledger`).
//!
//! - Grants arrive as `daily_free` (lazily, once per holder per UTC day, on the first
//!   balance read or reserve), `purchase` (idempotent on the order ref), `admin` or
//!   `refund` (a settled hold given back, once). Grants may expire.
//! - [`Credits::reserve`] holds units inside one `BEGIN IMMEDIATE` transaction after
//!   checking the entitlement (if asked), the holder's day cap (guests have their own,
//!   lower cap), the global day cap and the balance. Holds draw from the
//!   oldest-expiring grants first. Then [`Credits::settle`] or [`Credits::release`];
//!   an unsettled hold expires after the TTL. All three are status changes.
//! - Balance = unexpired grants - settled - live holds (per grant, via draws).
//! - Entitlements are (holder, feature) history rows; revoke is a new row.
//! - A lapse (no balance, expired entitlement) refuses new reserves only. It never
//!   touches or locks the holder's rows: [`Credits::export`] reads them all.
//! - Every `credits_` table is append-only (triggers refuse deletes; only a hold's
//!   status moves, once). Migrations are additive; disabled means inert (no routes,
//!   jobs or events); disabling never deletes.
//! - W5-05b routes ([`CreditsWeb`], `web*`): `GET /me`, `GET /me/history` and the
//!   audited admin grants behind `credits.grant`. No public reserve route.

mod credits;
mod entitle;
mod error;
mod export;
mod model;
mod reserve;
mod settle;
mod web;
mod web_admin;
mod web_gate;
mod web_host;
mod web_me;

use lilith_sdk::{MigrationSrc, Plugin};

pub use credits::Credits;
pub(crate) use error::{positive, sql_int, unsigned};
pub use error::{CreditError, Result};
pub use export::{EntitlementRow, Export, GrantRow, HoldRow};
pub use model::{system_clock, Clock, Config, Hold, Holder, Source, Spend, DAY_MS, GUEST_PREFIX};
pub use web::CreditsWeb;
pub use web_host::{config_from, Caller, Host, GRANT_PERM};

/// Migration plugin id (tables start with `credits_`).
pub const PLUGIN: &str = "credits";

/// The plugin, unwired: migrations, settings schema and `/ping` (manifest and contract
/// checks). The host mounts [`CreditsWeb`] instead, built on its store.
#[derive(Debug, Default, Clone, Copy)]
pub struct CreditsPlugin;

impl Plugin for CreditsPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json"))
    }
    fn routes(&self) -> Option<axum::Router> {
        Some(web::ping())
    }
}
