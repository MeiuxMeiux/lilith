//! Telemetry plugin wiring (BETA-E2E-02a): the real plugin over a store handle walled to
//! `telemetry_` (SECURITY-REVIEW-1 P9) and the host clock, so `GET /p/telemetry/schema`,
//! `POST /p/telemetry/ingest` and `POST /p/telemetry/forget` answer through the kernel gate
//! (disabled = 404, rows kept).
//! The two public POSTs run under their Anansi rows (`anansi_policy.toml`, BETA-PL-06):
//! size cap + per-IP/subnet/global rate, mounted around the whole app in `lib.rs`.
//! Off by default like every plugin (opt-in analytics); no IP or header is stored.

use std::sync::Arc;

use lilith_plugin_telemetry::{Schema, Telemetry, TelemetryPlugin};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store};

/// Plugin id (also its permission namespace).
pub const ID: &str = "telemetry";
/// Telemetry's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "telemetry_";

/// The telemetry plugin over `store`, ingest and forget wired.
pub fn plugin(store: &Store) -> Arc<dyn Plugin> {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("telemetry prefix");
    let t = Telemetry::new(handle, Schema::builtin(), Arc::new(super::now_ms));
    Arc::new(TelemetryPlugin::new(t))
}
