//! Coin (DS-23): a physical coin or key shown on the site, repointed through its
//! provider's API.
//!
//! - [`coins::Coins`] keeps each coin (`coin_coins`: label, provider base URL, key id
//!   and slug, vault token NAME or none, face images, current destination) and the
//!   append-only history of confirmed repoints (`coin_repoints`). Changes are audited.
//! - [`dest`] is the one URL rule: `https`, a real public host name, no credentials,
//!   no private or loopback address, at most [`dest::MAX_LEN`] bytes.
//! - [`provider`] builds `POST <base>/api/keys/repoint {id, destination}` with
//!   `Authorization: Bearer lilith-secret-ref:<token>` and reads `{ok, destination}`.
//! - [`repoint::repoint`] validates, sends through the host's egress port (recorded
//!   fixtures in tests), then stores the new destination with an old/new audit event.
//! - [`routes`]: public `GET /show/{slug}` (no token data) and the admin API
//!   (`coin.manage` / `coin.repoint`, both with a fresh step-up).
//!
//! A coin without a token is show-only: it renders, it never repoints.

pub mod coin;
pub mod coins;
pub mod dest;
pub mod provider;
pub mod repoint;
pub mod routes;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use coins::{Coin, Coins};
pub use routes::Host;

/// Egress capability every provider call is made under.
pub const CAP_REPOINT: &str = "coin:repoint";
/// The only vault name a coin may use (declared in the manifest's `secrets`).
pub const TOKEN: &str = "coin_token";

/// Errors from the service and the provider call.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad input: {0}")]
    Bad(&'static str),
    #[error("no such coin")]
    Missing,
    /// The coin has no token: show-only.
    #[error("show-only coin: no token set")]
    ShowOnly,
    /// Egress refused or failed (the message names no secret).
    #[error("provider unreachable: {0}")]
    Egress(String),
    #[error("provider answered {0}")]
    Status(u16),
    #[error("provider answer not understood: {0}")]
    Shape(&'static str),
    #[error(transparent)]
    Store(#[from] lilith_store::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

/// The plugin. `Default` has no service wired (manifest and contract checks only).
#[derive(Default, Clone)]
#[allow(missing_debug_implementations)] // holds service handles
pub struct CoinWeb {
    wired: Option<(Coins, Arc<dyn Host>)>,
}

impl CoinWeb {
    /// The plugin over the host's service and caller port; its routes mount.
    pub fn new(svc: Coins, host: Arc<dyn Host>) -> Self {
        Self {
            wired: Some((svc, host)),
        }
    }
}

impl Plugin for CoinWeb {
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
                sql: include_str!("../migrations/0002_shown.sql"),
            },
        ]
    }
    /// DS-95: one admin panel, `li-admin-coin` (ui/admin/coin), owner only.
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "coin".into(),
            title: "Coin".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "coin ok" }));
        Some(match &self.wired {
            Some((svc, host)) => r.merge(routes::router(svc.clone(), host.clone())),
            None => r,
        })
    }
}
