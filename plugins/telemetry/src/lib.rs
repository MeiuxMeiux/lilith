//! Telemetry, server half (W1-15): opt-in, schema-bound product analytics.
//!
//! - [`schema`]: `events.schema.json` declares every event; props are enums of short
//!   tokens or bounded ints, so no free text can be sent or stored.
//! - [`ingest`]: daily aggregates `(day, install_hash, name, props_json, count)` plus
//!   per-reason rejected counters. `install_hash` is an HMAC of the client's install id
//!   under a weekly salt ([`salt`]); salts are blanked by UPDATE after 8 days. No IP,
//!   user agent or header is stored. Forget = scoped `DELETE ... WHERE install_hash = ?`.
//! - [`routes`]: public `GET /schema`, `POST /ingest`, `POST /forget`.
//!
//! Off by default (plugins start disabled); disabled means inert (routes 404).
//! Tables start with `telemetry_`, migrations are additive, nothing wipes.

pub mod batch;
pub mod ingest;
pub mod routes;
pub mod salt;
pub mod schema;

use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use ingest::{Batch, Clock, Error, Incoming, Report, Telemetry};
pub use schema::{Reject, Schema};

/// The plugin. `Default` has no store wired: only `GET /schema` (built-in schema)
/// mounts, for manifest and contract checks.
#[derive(Debug, Default, Clone)]
pub struct TelemetryPlugin {
    t: Option<Telemetry>,
}

impl TelemetryPlugin {
    /// The plugin over the host's telemetry handle; ingest and forget mount.
    pub fn new(t: Telemetry) -> Self {
        Self { t: Some(t) }
    }
}

impl Plugin for TelemetryPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    fn routes(&self) -> Option<Router> {
        Some(match &self.t {
            Some(t) => routes::schema_router(t.schema().clone()).merge(routes::router(t.clone())),
            None => routes::schema_router(Schema::builtin()),
        })
    }
}
