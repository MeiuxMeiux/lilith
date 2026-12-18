//! Curtain (DS-22): coming-soon mode with preview links.
//!
//! - [`service::Curtain`] keeps the switch (append-only `curtain_switch`, newest row wins,
//!   none = off) and preview links (`curtain_links`, SHA-256 of the token at rest,
//!   expiring, revocable). Every change carries an audit event.
//! - [`gate`] holds the pure rules the host layer applies while the curtain is down:
//!   admin, hooks, health and static code assets stay open; every other path (pages,
//!   media, feeds, plugin pages, anything odd) gets the teaser page unless a live preview
//!   cookie or a staff session lets it by; `/robots.txt` disallows all; noindex everywhere.
//! - [`routes`]: `GET /enter/{token}` (public door: cookie + redirect home) and the
//!   owner-only admin API (`curtain.manage`).
//!
//! Registration is compile-time only. Tables start with `curtain_`, migrations are
//! additive, routes mount under `/p/curtain`. Disabled means inert; nothing deletes.

pub mod gate;
pub mod layer;
pub mod links;
pub mod routes;
pub mod service;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use links::Link;
pub use routes::Host;
pub use service::{Clock, Curtain, State};

/// Errors from the service.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad input: {0}")]
    Bad(&'static str),
    #[error(transparent)]
    Store(#[from] lilith_store::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

/// The plugin. `Default` has no service wired (manifest and contract checks only).
#[derive(Default, Clone)]
#[allow(missing_debug_implementations)] // holds service handles
pub struct CurtainWeb {
    wired: Option<(Curtain, Arc<dyn Host>)>,
}

impl CurtainWeb {
    /// The plugin over the host's service and caller port; its routes mount.
    pub fn new(svc: Curtain, host: Arc<dyn Host>) -> Self {
        Self {
            wired: Some((svc, host)),
        }
    }
}

impl Plugin for CurtainWeb {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    /// One admin panel, `li-admin-curtain` (ui/admin/curtain), owner only.
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        vec![lilith_sdk::Panel {
            id: "curtain".into(),
            title: "Curtain".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "curtain ok" }));
        Some(match &self.wired {
            Some((svc, host)) => r.merge(routes::router(svc.clone(), host.clone())),
            None => r,
        })
    }
}
