//! Lifecycle errors. Every variant names the plugin(s) involved.

use lilith_store::migrate;

/// Why a lifecycle step was refused. A refused enable leaves the plugin disabled.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Registration or contribution check failed in the SDK (manifest, lint, ownership).
    #[error(transparent)]
    Sdk(#[from] lilith_sdk::Error),
    #[error("plugin {plugin}: requires {requires}, which is not registered")]
    MissingDependency { plugin: String, requires: String },
    /// The ids along the cycle, first id repeated at the end (`a -> b -> a`).
    #[error("plugin dependency cycle: {}", .0.join(" -> "))]
    Cycle(Vec<String>),
    #[error("plugin {plugin}: dependency {dependency} is not enabled")]
    DependencyDisabled { plugin: String, dependency: String },
    #[error("plugin {plugin}: still required by enabled plugin {by}")]
    RequiredBy { plugin: String, by: String },
    #[error("plugin {0}: not registered")]
    Unknown(String),
    #[error("plugin {plugin}: migration refused: {source}")]
    Migrate {
        plugin: String,
        #[source]
        source: migrate::Error,
    },
    /// The host's RBAC refused the plugin's `[[permissions]]` (A2-10).
    #[error("plugin {plugin}: permissions refused: {reason}")]
    Perms { plugin: String, reason: String },
    /// The plugin's `on_enable` hook refused (W1-13b); the plugin was turned back off.
    #[error("plugin {plugin}: enable hook refused: {reason}")]
    Hook { plugin: String, reason: String },
    #[error("plugin store: {0}")]
    Store(#[from] lilith_store::Error),
}
