//! Changelog plugin wiring (DS-76): the real plugin over a store handle walled to
//! `changelog_` (SECURITY-REVIEW-1 P9) and the host clock, so `GET /p/changelog/` and
//! `GET /p/changelog/whats-new.json` answer through the kernel gate (disabled = 404, rows
//! kept). Off by default; a product turns on feature `changelog`.

use std::sync::Arc;

use lilith_plugin_changelog::{Changelog, ChangelogPlugin};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store};

/// Plugin id (also its permission namespace).
pub const ID: &str = "changelog";
/// Changelog's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "changelog_";

/// The changelog plugin over `store`, its public pages wired.
pub fn plugin(store: &Store) -> Arc<dyn Plugin> {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("changelog prefix");
    let log = Changelog::new(handle, Arc::new(super::now_ms));
    Arc::new(ChangelogPlugin::new(log))
}
