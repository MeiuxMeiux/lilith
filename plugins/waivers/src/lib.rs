//! Waivers (DD-04): versioned documents, an e-signature per dependent, attestations,
//! a hash-chained evidence trail and a PDF of every signed copy.
//!
//! - [`Waivers::publish`] adds an insert-only version (text sha256, expiry by days or
//!   season end); a new version changes nothing already signed.
//! - [`Waivers::sign`] stores one signature per (version, dependent, signer): typed name,
//!   drawn path, salted ip/ua hashes only, and the PDF ([`pdf`], std-only) put once in
//!   the host's object store, its key and sha256 on the row.
//! - [`Waivers::valid_for`] is the gate API: latest-only or any unexpired, per document.
//! - [`Waivers::attest`] / [`Waivers::verify`]: a stated field plus staff verify.
//! - Admin drafts ([`Waivers::draft`], [`Waivers::publish_draft`], step-up on publish)
//!   and the signed list ([`admin_list`]); initials on `[initials]` clauses ([`clauses`]).
//! - Every row lands on the evidence chain ([`chain`]); publish, sign, revoke and verify
//!   also write the host audit row in the same transaction.
//!
//! Own tables (`waivers_`), additive, disabled = inert, never deletes. Dependent ids
//! are opaque strings; the host decides who may sign for whom ([`Host::may_sign`]).

mod admin;
pub mod admin_list;
mod attest;
pub mod attest_cfg;
pub mod chain;
pub mod clauses;
pub mod copy;
pub mod day;
mod docs;
mod host;
pub mod model;
pub mod path;
pub mod pdf;
mod read;
mod routes;
mod routes_admin;
mod routes_member;
mod routes_pdf;
mod routes_staff;
mod sign;
mod valid;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};
use lilith_storage::ObjectStore;
use lilith_store::PluginStore;

pub use attest::Attestation;
pub use host::Dependent;
pub use model::{Clock, Error, Expiry, Result, SignIn, Signed, Version};
pub use routes::{Host, MANAGE, VERIFY};

/// Plugin id (table prefix `waivers_`, permission namespace).
pub const ID: &str = "waivers";

/// Where signed copies are stored (content-addressed, written once).
pub type Objects = Arc<dyn ObjectStore + Send + Sync>;

/// The service over the host's walled store, object store and clock.
#[derive(Clone)]
pub struct Waivers {
    db: PluginStore,
    objects: Objects,
    clock: Clock,
}

impl std::fmt::Debug for Waivers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Waivers")
    }
}

impl Waivers {
    /// `db` walled to `waivers_` (with the host audit sink), `objects` for the PDFs.
    pub fn new(db: PluginStore, objects: Objects, clock: Clock) -> Self {
        Self { db, objects, clock }
    }
    fn now(&self) -> i64 {
        (self.clock)()
    }
}

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct WaiversPlugin {
    web: Option<(Waivers, Arc<dyn Host>)>,
}

impl std::fmt::Debug for WaiversPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WaiversPlugin")
    }
}

impl WaiversPlugin {
    pub fn new(w: Waivers, host: Arc<dyn Host>) -> Self {
        Self {
            web: Some((w, host)),
        }
    }
}

impl Plugin for WaiversPlugin {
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
                sql: include_str!("../migrations/0002_drafts.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "waivers ok" }));
        Some(match &self.web {
            Some((w, h)) => r.merge(routes::router(w.clone(), h.clone())),
            None => r,
        })
    }
}
