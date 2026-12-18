//! Echo (W4-07b): sharing surfaces for a site.
//! - [`cards`]: OG card PNGs (1200x630, skin palette, escaped text) cached by content
//!   hash; [`cards::EchoOg`] is the site's `OgImage`.
//! - [`qr_svg`]: QR SVG through lilith-auth's encoder (no second encoder).
//! - [`share`]: tokens stored hashed, with expiry and revoke.
//! - [`embed`]: the one route allowed to set `frame-ancestors` (kernel extension).
//!
//! The plugin mounts at `/p/echo` ([`routes`]); disabled = 404, rows kept.

pub mod card;
pub mod cards;
pub mod embed;
pub mod render;
pub mod routes;
pub mod share;
pub mod share_revoke;
mod text;

use std::sync::Arc;

use axum::Router;
use lilith_kernel::http::FrameAncestors;
use lilith_sdk::{MigrationSrc, Plugin};

pub use card::{CardInput, Palette};
pub use cards::{Cards, EchoOg, Live};
pub use routes::{Caller, Gate, SHARE_MANAGE_PERM, SHARE_PERM};
pub use share::{Clock, Shares};

/// Plugin id (table prefix and permission namespace).
pub const ID: &str = "echo";

/// A self-contained QR SVG for `data`; `None` when it does not fit (over 666 bytes).
pub fn qr_svg(data: &str) -> Option<String> {
    lilith_auth::devices::qr::Qr::encode(data.as_bytes())
        .ok()
        .map(|q| q.svg())
}

/// Everything the routes share.
pub struct Echo {
    pub cards: Arc<Cards>,
    pub shares: Shares,
    pub gate: Arc<dyn Gate>,
    /// Site origin, no trailing slash (share URLs, QR targets, embed links).
    pub origin: String,
    /// The embed route's framing list.
    pub frame: FrameAncestors,
}

impl std::fmt::Debug for Echo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Echo")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// The plugin. `Default` has no state (manifest and contract checks only).
#[derive(Debug, Default)]
pub struct EchoPlugin {
    echo: Option<Arc<Echo>>,
}

impl EchoPlugin {
    pub fn new(echo: Echo) -> Self {
        Self {
            echo: Some(Arc::new(echo)),
        }
    }
}

impl Plugin for EchoPlugin {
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
        Some(match &self.echo {
            Some(e) => routes::router(e.clone()),
            None => Router::new(),
        })
    }
}
