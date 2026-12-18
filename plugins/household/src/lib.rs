//! Household (DD-02): a member (guardian) owns dependents who never sign in, emergency
//! contacts and authorized pickup persons.
//!
//! - Medical/allergy/dietary detail is sealed by the host vault ([`Sealer`], purpose
//!   `medical`); lists carry flags only (`has_allergy`, dietary tags, `has_notes`).
//! - A sealed read needs `household.medical.view` and a typed reason ([`Household::medical`]).
//! - Every profile view or change writes an access-log row ([`access`]), the general
//!   profile audit later profile features reuse.
//! - Pickup codes are shown once; only a keyed MAC is stored, verified in constant time
//!   and rate-limited per staff member ([`code`]).
//! - Photos (kid: guardian consent required) live in a private object store.
//! - [`Household::purge`] clears sealed fields and photos after the season setting,
//!   keeping ids; [`Household::export`] and delete requests for the guardian.
//!
//! Own tables (`household_`), additive, disabled = inert.

pub mod access;
pub mod code;
mod export;
pub mod files;
pub mod files_read;
pub mod kids;
mod medical;
pub mod model;
mod multipart;
pub mod notes;
mod people;
mod photos;
mod ports;
mod purge;
mod routes;
mod routes_admin;
mod routes_files;
mod routes_own;
mod routes_profile;
mod staff;
pub mod subject;
pub mod tags;
pub mod timeline;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};
use lilith_storage::ObjectStore;
use lilith_store::PluginStore;

pub use access::{Entry, Kind};
pub use model::{Clock, Contact, Error, Kid, Pickup, Result};
pub use ports::{Host, Sealer};
pub use routes::{MANAGE, MEDICAL, OWN, VIEW};
pub use staff::Row;
pub use timeline::{Profile, Subject};

/// Plugin id (table prefix `household_`, permission namespace).
pub const ID: &str = "household";
/// The vault seal purpose (`seal:medical` in plugin.toml).
pub const PURPOSE: &str = "medical";

/// Where private photos are stored.
pub type Objects = Arc<dyn ObjectStore + Send + Sync>;

/// The service over the walled store, the vault seal, private photos and a clock.
#[derive(Clone)]
pub struct Household {
    db: PluginStore,
    sealer: Arc<dyn Sealer>,
    objects: Objects,
    clock: Clock,
}

impl std::fmt::Debug for Household {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Household")
    }
}

impl Household {
    pub fn new(db: PluginStore, sealer: Arc<dyn Sealer>, objects: Objects, clock: Clock) -> Self {
        Self {
            db,
            sealer,
            objects,
            clock,
        }
    }
    fn now(&self) -> i64 {
        (self.clock)()
    }
}

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct HouseholdPlugin {
    web: Option<(Household, Arc<dyn Host>)>,
}

impl std::fmt::Debug for HouseholdPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HouseholdPlugin")
    }
}

impl HouseholdPlugin {
    pub fn new(h: Household, host: Arc<dyn Host>) -> Self {
        Self {
            web: Some((h, host)),
        }
    }
}

impl Plugin for HouseholdPlugin {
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
                sql: include_str!("../migrations/0002_profile.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "household ok" }));
        Some(match &self.web {
            Some((h, host)) => r.merge(routes::router(h.clone(), host.clone())),
            None => r,
        })
    }
}
