//! Genart: generated art and copy through paid providers, behind a $0 default cap.
//!
//! G9-01 ships the provider layer ([`providers`]): text and image traits, OpenRouter,
//! ImageRouter and generic OpenAI-compatible adapters, a daily model-list cache and a
//! per-model price table. Every call goes through the plugin's `caps::Ctx` egress port;
//! an unknown price refuses before any request. Tables start with `genart_`, migrations
//! are additive, disabled means inert.
//!
//! G9-02 adds [`budget`]: quote, reserve on the host spend ledger, commit or release;
//! a $0 cap refuses with a hint on how an owner raises it; repeats are served at $0.
//!
//! G9-04 adds [`local`]: the free path (palette remap, duotone, procedural backgrounds,
//! crop, OG image). Offline, no egress port, deterministic bytes, re-encoded and capped.

pub mod budget;
pub mod local;
pub mod providers;

use lilith_sdk::{MigrationSrc, Plugin};

/// The plugin. Hooks left out default to "contributes nothing".
#[derive(Debug, Default, Clone, Copy)]
pub struct Genart;

impl Plugin for Genart {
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
                sql: include_str!("../migrations/0002_results.sql"),
            },
        ]
    }
}
