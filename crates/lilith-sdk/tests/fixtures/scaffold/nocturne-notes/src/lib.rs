//! Nocturne Notes: a lilith plugin scaffolded by `lilith plugin new nocturne-notes`.
//!
//! Registration is compile-time only: the host lists `NocturneNotes` in its plugins.
//! Tables start with `nocturne_notes_`, migrations are additive, routes mount under
//! `/p/nocturne-notes`. Disabled means inert; disabling never deletes data.

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

/// The plugin. Hooks left out default to "contributes nothing".
#[derive(Debug, Default, Clone, Copy)]
pub struct NocturneNotes;

impl Plugin for NocturneNotes {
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
        Some(Router::new().route("/hello", get(|| async { "hello from Nocturne Notes" })))
    }
}
