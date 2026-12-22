//! Runs (DD-06): product-neutral scheduled, seated runs.
//!
//! - Templates ([`sched`]) (any weekdays, start, block length, date range, skip dates)
//!   generate runs, closed by default; [`moves`] moves one run or bulk-edits future runs
//!   with a preview and one notice row per affected guardian.
//! - A global switch (`booking_enabled`, default off) plus a per-run `open` flag; with the
//!   switch off every public write is refused.
//! - Holds ([`tx`]): a seat per dependent, held for `hold_minutes`; capacity = min(run seats, crew
//!   cap), checked in one `BEGIN IMMEDIATE` (held counts as taken until it expires).
//! - The gate ([`gate`]): `confirmed` only if every [`Requirement`] says yes at the run date, in the
//!   transaction; a refusal records `pending_checks` and an audit event.
//! - Price ([`price`]): list price + a named promo, sibling discount, coupons (stacking by admin
//!   rule only), add-ons ([`addons`]): all frozen on the seat at hold.
//! - [`waitlist`] timed offers; [`refund`] tiers as data; [`pay`] manual mark-paid.
//! - The board ([`board`]): paid state ([`payment_mark`]), admin-defined checks ([`reqcheck`]).
//! - [`roles`]: staff roles as data (the host seeds them). Own `runs_` tables, additive.

pub mod addons;
pub mod board;
pub mod board_csv;
mod board_gate;
pub mod cancel;
pub mod checks;
pub mod config;
pub mod credit;
mod debug;
pub mod gate;
pub mod incidents;
pub mod legs;
pub mod manifest;
pub mod menu;
pub mod model;
pub mod moves;
pub mod pay;
pub mod payment_mark;
pub mod policy;
pub mod policy_rules;
mod ports;
pub mod price;
pub mod prices;
mod promos;
pub mod raincheck;
pub mod read;
pub mod refund;
pub mod report;
pub mod reqcheck;
pub mod roles;
pub mod run;
pub mod sched;
pub mod stops;
mod tpl;
pub mod tx;
pub mod waitlist;
mod web;
mod web_admin;
mod web_badge;
mod web_board;
mod web_board_edit;
mod web_board_io;
pub mod web_day;
mod web_money;
mod web_prices;
mod web_public;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};
use lilith_store::PluginStore;

pub use model::{Clock, Error, Result, Seat};
pub use ports::{Busy, Crew, Host, NoCrew, Requirement};
pub use run::Run;
pub use web::{BOOK, MANAGE};

/// Plugin id (table prefix `runs_`, permission namespace).
pub const ID: &str = "runs";

/// The service over the walled store, the requirement providers, crew and a clock.
#[derive(Clone)]
pub struct Runs {
    db: PluginStore,
    gates: Arc<Vec<Arc<dyn Requirement>>>,
    crew: Arc<dyn Crew>,
    clock: Clock,
    busy: Option<Busy>,
}

impl Runs {
    pub fn new(
        db: PluginStore,
        gates: Vec<Arc<dyn Requirement>>,
        crew: Arc<dyn Crew>,
        clock: Clock,
    ) -> Self {
        Self {
            db,
            gates: Arc::new(gates),
            crew,
            clock,
            busy: None,
        }
    }
    fn now(&self) -> i64 {
        (self.clock)()
    }
}

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct RunsPlugin {
    web: Option<(Runs, Arc<dyn Host>)>,
}

impl RunsPlugin {
    pub fn new(r: Runs, host: Arc<dyn Host>) -> Self {
        Self {
            web: Some((r, host)),
        }
    }
}

impl Plugin for RunsPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let m = |version, sql| MigrationSrc { version, sql };
        vec![
            m(1, include_str!("../migrations/0001_init.sql")),
            m(2, include_str!("../migrations/0002_board.sql")),
            m(3, include_str!("../migrations/0003_credits.sql")),
            m(4, include_str!("../migrations/0004_dayof.sql")),
        ]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "runs ok" }));
        Some(match &self.web {
            Some((x, host)) => r.merge(web::router(x.clone(), host.clone())),
            None => r,
        })
    }
}
