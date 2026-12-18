//! Channels (LILITH-W7-06): chat platforms behind
//! one [`Adapter`] contract.
//!
//! - [`contract`]: [`Caps`], [`Peer`], [`Outbound`], [`Receipt`], [`SendError`], [`Adapter`].
//! - [`render`]: capability degradation. Buttons become a numbered list, pictures become
//!   links, markup is stripped, long text splits on the best boundary ([`split`]).
//! - [`outbox`]: the only way a message reaches a person; recipient and body sealed by the
//!   host's [`Seal`] port, rows never deleted. [`Worker`] is the only caller of
//!   `Adapter::transmit` (scripts/cerberus.sh enforces it).
//! - [`loopback`]: the first adapter, in memory (dev previews and conformance tests).
//!
//! Tables start with `channels_`, migrations are additive, the handle is the host's walled
//! `PluginStore`. Disabled means inert: nothing runs and nothing deletes.

pub mod contract;
mod due;
pub mod loopback;
mod menu;
pub mod outbox;
mod registry;
pub mod render;
pub mod split;
mod worker;

use lilith_sdk::{MigrationSrc, Plugin};

pub use contract::{Adapter, Attachment, Caps, Health, Outbound, Peer, Receipt, SendError};
pub use loopback::Loopback;
pub use outbox::{Clock, Msg, Outbox, RowView, Seal};
pub use registry::{Registry, Stepped};
pub use render::{pick, render, Image, Menu, Reply};
pub use worker::Worker;

/// Plugin id (table prefix `channels_`).
pub const PLUGIN: &str = "channels";

/// Typed channel failures.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("sealer: {0}")]
    Seal(String),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The plugin: manifest and migrations (the host wires the outbox and worker).
#[derive(Debug, Default, Clone, Copy)]
pub struct ChannelsPlugin;

impl Plugin for ChannelsPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
}
