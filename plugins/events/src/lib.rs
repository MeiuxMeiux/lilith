//! Events (DS-10): gigs, radio slots and residencies with venues.
//!
//! - [`Events`] keeps `events_items` and `events_venues` (walled to `events_`, every
//!   write audited). Rows start as drafts; only `public` rows that are announced,
//!   cancelled or past (and not of the `private` kind) reach [`public::Public`].
//! - [`public`] splits upcoming from past in each event's own time zone; cancelled
//!   events stay listed, marked to be struck through.
//! - Public outputs: `list.json` (with schema.org `MusicEvent` JSON-LD, [`jsonld`]),
//!   `feed.ics` and `/{id}.ics` ([`ics`]). Private notes have no field in any of them.
//! - [`admin`]: the staff API (`events.edit` for events, `events.manage` for venues).
//!
//! Registration is compile-time only. Tables start with `events_`, migrations are
//! additive, routes mount under `/p/events`. Disabled means inert; nothing deletes.

pub mod admin;
pub mod ics;
pub mod input;
pub mod jsonld;
pub mod model;
pub mod poster; // DS-48
pub mod public;
pub mod routes;
pub mod service;
pub mod venue;

use std::sync::Arc;

use axum::http::HeaderMap;
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};

pub use model::{Event, Input, Kind, Status};
pub use routes::Site;
pub use service::{Clock, Events};

/// Errors from the service.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad input: {0}")]
    Bad(&'static str),
    #[error(transparent)]
    Store(#[from] lilith_store::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

/// Host services: who is calling and what they hold, both read live.
pub trait Host: Send + Sync {
    /// The signed-in member's id, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// A PNG poster of `content` ([`poster::content`]) at `size`; `None` = no renderer.
    fn poster(
        &self,
        _content: &std::collections::BTreeMap<String, String>,
        _size: &str,
    ) -> Option<Vec<u8>> {
        None
    }
}

/// The plugin. `Default` has no service wired (manifest and contract checks only).
#[derive(Default, Clone)]
#[allow(missing_debug_implementations)] // holds service handles
pub struct EventsWeb {
    wired: Option<(Events, Arc<dyn Host>, Site)>,
}

impl EventsWeb {
    /// The plugin over the host's service, caller port and site identity.
    pub fn new(svc: Events, host: Arc<dyn Host>, site: Site) -> Self {
        Self {
            wired: Some((svc, host, site)),
        }
    }
}

impl Plugin for EventsWeb {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    /// One admin panel, `li-events` (ui/admin/events).
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "events".into(),
            title: "Events".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "events ok" }));
        Some(match &self.wired {
            Some((svc, host, site)) => {
                r.merge(routes::router(svc.clone(), host.clone(), site.clone()))
            }
            None => r,
        })
    }
}
