//! Calendar plugin (DS-15): one [`CalendarProvider`] trait, ICS providers first.
//! - ics-out ([`IcsOut`]): booked entries in a private feed at
//!   `/p/calendar/feed/<token>.ics`; [`Calendar::rotate_token`] kills the old URL.
//! - ics-in ([`IcsIn`]): the owner's secret ICS address, checked ([`check_url`]) and
//!   sealed by the host vault, fetched through lilith-egress (`calendar:import`) by the
//!   `calendar.sync` job every 10 minutes into busy blocks (start and end only).
//! - google ([`google::Google`]): OAuth (state + PKCE), freebusy on one chosen calendar,
//!   events written on accept and deleted on cancel, reconcile on drift (fixtures only).
//! - [`FixtureProvider`]: in memory, for other plugins' tests.
//!
//! A failed sync is banner state ([`Health`]); it never blocks a booking decision.

mod error;
mod feed;
pub mod google;
pub mod ics;
mod ics_in;
pub mod parse;
mod parse_time;
mod provider;
mod source;
mod store;
mod sync;
mod web;
mod web_admin; // OH-36: owner mints the feed URL
mod web_import; // the owner's private ICS address

use lilith_sdk::{MigrationSrc, Plugin};

pub use error::{CalError, Result};
pub use feed::IcsOut;
pub use ics_in::IcsIn;
pub use jiff::tz::TimeZone;
pub use provider::{CalendarProvider, Entry, FixtureProvider, Health, Span};
pub use source::{check_url, host_allowed, Fetch, FetchFail, Seal};
pub use source::{CAP_IMPORT, ICS_IN, IMPORT_HOSTS, MAX_URL};
pub use store::{Calendar, Clock, FEED_PAST_MS, MAX_FIELD};
pub use sync::{Synced, STALE_MS, SYNC_EVERY_MS};
pub use web::{ping, router};
pub use web_admin::{admin, FeedGate, Refused, MANAGE_PERM, ROTATE_ACTION};
pub use web_import::{import_admin, IMPORT_CLEAR, IMPORT_SET};

/// The owner's zone by IANA name; unknown or empty reads as UTC.
pub fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

/// Plugin id (table prefix `calendar_`, job prefix `calendar.`).
pub const PLUGIN: &str = "calendar";
/// The sync job kind (host: recurring each minute; the plugin decides when it is due).
pub const SYNC_JOB: &str = "calendar.sync";
/// Seal purpose for the import address (manifest `seal:import`).
pub const SEAL_PURPOSE: &str = "import";

/// The unwired plugin: manifest, migrations and the ping route.
#[derive(Debug, Default, Clone, Copy)]
pub struct CalendarPlugin;

impl Plugin for CalendarPlugin {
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
                sql: include_str!("../migrations/0002_google.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<axum::Router> {
        Some(web::ping())
    }
}
