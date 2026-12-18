//! Registration errors and warnings. Every message names the plugin id.

use crate::ApiVersion;

/// Why a plugin was refused. Nothing is registered when this is returned.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("plugin manifest: {0}")]
    Manifest(String),
    #[error("plugin {plugin}: invalid manifest: {reason}")]
    Invalid { plugin: String, reason: String },
    #[error("plugin {plugin}: api {found} is not supported (host api {host})")]
    Api {
        plugin: String,
        found: ApiVersion,
        host: ApiVersion,
    },
    #[error("plugin {plugin}: missing required capability {capability}")]
    MissingCapability { plugin: String, capability: String },
    #[error("plugin {plugin}: migration v{version} refused: {reason}")]
    Migration {
        plugin: String,
        version: u32,
        reason: String,
    },
    #[error("plugin {plugin}: {reason}")]
    Contribution { plugin: String, reason: String },
    #[error("plugin {0}: already registered")]
    Duplicate(String),
    #[error("plugin {0}: not registered")]
    Unknown(String),
}

/// Something the host should print; the plugin still loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// `kind` is not one this SDK knows; it is kept as written.
    UnknownKind { plugin: String, kind: String },
    /// The manifest targets a newer minor API than the host.
    NewerMinor {
        plugin: String,
        found: ApiVersion,
        host: ApiVersion,
    },
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Warning::UnknownKind { plugin, kind } => {
                write!(f, "plugin {plugin}: unknown kind {kind:?}, loaded anyway")
            }
            Warning::NewerMinor {
                plugin,
                found,
                host,
            } => write!(f, "plugin {plugin}: api {found} is newer than host {host}"),
        }
    }
}
