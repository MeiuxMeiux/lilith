//! Licensing, server half (card W1-13 / L11-07): license keys, Ed25519-signed leases
//! and revocations for a product. No network, no price logic, no egress.
//!
//! - [`key`]: human keys, 5x5 Crockford base32 with a check symbol; only a hash is stored.
//! - [`lease`]: canonical JSON lease, clock skew (+-10 min) and grace math.
//! - [`sign`]: lease text, public key text, verification with the public key alone.
//! - [`signer`]: signing key made on enable, sealed via `ctx.seal("licensing")`.
//! - [`issue`]: issue keys, lease/renew per device (seat limit), revoke (a new row).
//! - [`admin`] + [`routes`]: the owner's list, issue and revoke at `/p/licensing/admin/*`
//!   (live permission, step-up on writes, audited); the host wires them.
//! - [`routes_lease`]: the public `POST /p/licensing/lease` (typed key to signed lease).
//! - [`clients`] + [`routes_clients`]: the private clients registry (Y16-01), revisions only.
//! - [`client`]: the app side, offline: verify + bind to this machine, local never gated.
//!
//! Registration is compile-time only. Tables start with `licensing_`, the migration is
//! additive, routes mount under `/p/licensing`. Disabled means inert; nothing deletes.

pub mod admin;
pub mod client;
pub mod clients;
mod clients_form;
mod clients_rows;
pub mod error;
pub mod issue;
pub mod key;
pub mod lease;
pub mod routes;
pub mod routes_clients;
pub mod routes_lease;
mod rows;
pub mod sign;
pub mod signer;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use admin::{Keys, NewKey};
pub use client::{Activation, Entitled, Scope};
pub use clients::{Clients, NewClient};
pub use clients_rows::{Activity, ClientRow};
pub use error::Error;
pub use issue::{issue_key, lease as lease_for, revoke, Issued, Terms};
pub use key::{HumanKey, KeyError};
pub use lease::{Lease, LeaseError, Status, SKEW_SECS};
pub use rows::{KeyRow, LeaseRow};

/// The plugin. Hooks left out default to "contributes nothing".
#[derive(Debug, Default, Clone, Copy)]
pub struct Licensing;

impl Plugin for Licensing {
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
                sql: include_str!("../migrations/0002_labels.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_clients.sql"),
            },
        ]
    }
    /// L1-05 `li-admin-licences` (ui/admin/licences); Y16-01 `li-admin-clients`.
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        let panel = |id: &str, title: &str| lilith_sdk::Panel {
            id: id.into(),
            title: title.into(),
        };
        vec![panel("licences", "Licences"), panel("clients", "Clients")]
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/ping", get(|| async { "licensing ok" })))
    }
}

/// Lowercase hex.
pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
