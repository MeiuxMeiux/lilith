//! Funnels (F8-06): the engine behind `/p/funnels`, with no host code in it.
//!
//! - [`Book`] holds funnels, their ordered steps ([`StepKind`]: landing, capture,
//!   thank-you, download) and each step's weighted variants in draft or live state.
//! - [`assign`] picks a live variant from a keyed hash (the vault's MAC) of a
//!   first-party id, so a visitor keeps their variant and no IP is stored.
//! - [`leads`] stores sign-ups: the address sealed, a MAC for duplicates, a mask for
//!   lists, the consent text, and a status (new, contacted, won, lost).
//! - [`ports`] names what the host supplies: bot check, mail subscribe, session and
//!   the seal. The plugin sends nothing itself.
//!
//! - [`web`] (F8-07) serves live steps at `/p/funnels/{slug}` without JavaScript, takes
//!   the capture POST and answers the admin read API; [`stats`] keeps daily aggregates.
//! - [`starter`] (F8-08) makes a funnel from a starter in `templates/funnels/`; the
//!   admin write API ([`web::edit`]) edits words, duplicates a variant and goes live.
//!
//! Registration is compile-time. Routes mount under `/p/funnels`; disabled = inert.

pub mod assign;
mod book;
pub mod copy;
mod edit;
mod error;
pub mod leads;
pub mod model;
pub mod ports;
pub mod starter;
pub mod stats;
mod variants;
pub mod web;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use book::{Book, Clock};
pub use copy::Copy;
pub use edit::Summary;
pub use error::{Error, Result};
pub use model::{LeadStatus, Step, StepKind, Variant, VariantState};
pub use ports::{BotCheck, MailList, Sealer, Session};

/// Plugin id (table prefix `funnels_`, permission namespace).
pub const ID: &str = "funnels";

/// The plugin without its web half: manifest, migrations and the probe.
#[derive(Debug, Default, Clone)]
pub struct Funnels;

/// The plugin with its web half wired to host ports (what lilithd mounts).
#[allow(missing_debug_implementations)] // holds host ports, never printed
pub struct Mounted(pub web::Web);

impl Plugin for Mounted {
    fn manifest(&self) -> &'static str {
        Funnels.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Funnels.migrations()
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        Funnels.panels()
    }
    fn routes(&self) -> Option<Router> {
        Funnels
            .routes()
            .map(|r| r.merge(web::router(self.0.clone())))
    }
}

impl Plugin for Funnels {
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
                sql: include_str!("../migrations/0002_daily.sql"),
            },
        ]
    }
    /// L1-10: the Funnels panel (`li-admin-funnels`, nav entry `funnels`).
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "funnels".into(),
            title: "Funnels".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/ping", get(|| async { "funnels ok" })))
    }
}
