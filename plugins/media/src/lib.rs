//! Media (plugin `media`): a library of uploaded images, audio and files.
//!
//! - [`sniff`] types an upload by content only and caps it per kind.
//! - [`variants`] re-encodes rasters (EXIF gone) into `orig` plus 390/768/1440 widths
//!   (fallback + WebP when smaller, never an upscale); [`svg`] sanitizes SVG.
//! - [`policy`] holds alt, credit, licence, source URL, consent, focal point, and the
//!   portrait rule: `generated` and `has_person` never together.
//! - [`Library`] stores objects through lilith-storage (local or bucket, never listed)
//!   and rows in `media_items` / `media_variants` / `media_uses`.
//! - [`routes`]: public bytes only for items a published owner uses; staff routes ask
//!   the [`Host`] for the caller and live RBAC (`media.upload`, `media.manage`).
//!
//! Tables start with `media_`, migrations are additive, routes mount under `/p/media`.
//! Disabled means inert; nothing deletes (retiring sets `retired_at`).

mod error;
pub mod host;
mod library;
pub mod policy;
mod preview;
mod read;
mod retire;
mod retire_web;
pub mod routes;
pub mod sniff;
pub mod svg;
pub mod variants;
mod write;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};

pub use error::{Error, Result};
pub use host::{Caller, Host, MANAGE_PERM, UPLOAD_PERM};
pub use library::{Clock, Library, Objects};
pub use policy::{Consent, Meta};
pub use read::{id_of, src, Item, Variant};
pub use sniff::{Caps, Sniffed};

/// The plugin. `Default` has no library wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct Media {
    wired: Option<(Library, Arc<dyn Host>)>,
}

impl std::fmt::Debug for Media {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Media")
            .field("wired", &self.wired.is_some())
            .finish()
    }
}

impl Media {
    /// The plugin over the host's library; every route mounts.
    pub fn new(lib: Library, host: Arc<dyn Host>) -> Self {
        Self {
            wired: Some((lib, host)),
        }
    }
}

impl Plugin for Media {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    /// One admin panel, `li-admin-media` (ui/admin/media): the library.
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "media".into(),
            title: "Media".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "media ok" }));
        Some(match &self.wired {
            Some((lib, host)) => r.merge(routes::router(lib.clone(), host.clone())),
            None => r,
        })
    }
}
