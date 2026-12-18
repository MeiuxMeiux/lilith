//! lilith-sdk: the stable surface compiled (T1) plugins build against (card P4-01).
//!
//! - [`Manifest`]: the `plugin.toml` schema (unknown fields refused, except `[extra]`).
//! - [`ApiVersion`]: `api = "MAJOR.MINOR"`; a newer minor or an unknown kind loads with a
//!   [`Warning`], a newer major is refused.
//! - [`Plugin`]: contribution hooks (migrations, routes, panels, blocks, jobs, events, MCP
//!   tools, CLI subcommands), all defaulting to "nothing".
//! - [`Registry`]: validates and registers plugins; only enabled plugins contribute.
//!
//! Registration is compile-time only: plugins are crates linked by cargo feature and
//! handed to `Registry::register`. There is no dynamic loading and no `unsafe`.
//!
//! Features (W1-41): `store` (caps `Ctx`), `http` (`Plugin::routes`), `host` (both +
//! `Registry`, the default). Without them the crate is std + serde only.

mod api;
pub mod caps;
mod error;
mod manifest;
pub mod meta;
mod nav;
mod nav_space;
pub mod owned;
mod plugin;
mod portal;
#[cfg(feature = "host")]
mod registry;
mod validate;

pub use api::{ApiVersion, Compat, API};
pub use error::{Error, Warning};
pub use manifest::{Budget, Manifest, KNOWN_KINDS};
pub use nav::NavEntry;
pub use nav_space::{space_of, Space, BUILTIN_SPACES};
pub use plugin::{
    Block, CliCommand, Event, EventHandler, JobHandler, McpTool, MigrationSrc, Panel, Plugin,
};
pub use portal::{safe_href, PortalEntry};
#[cfg(feature = "host")]
pub use registry::Registry;
