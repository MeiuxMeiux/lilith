//! Desk (W4-09): the editorial workflow on content. Stories (news, feature, column,
//! opinion, guide) move pitch -> accepted -> draft -> pending -> published | rejected
//! by the table in [`model::TRANSITIONS`]; each move names a `desk.*` permission read
//! live through the host's [`Ports::can`], is logged in `desk_transitions` and audited
//! (the walled store handle's host sink) in the same transaction. A review lock keeps a second editor off a pending story
//! (409 with holder and expiry); draft links share a read-only draft by hashed token;
//! the publish checklist gates publish, which writes through content's public API.
//! Machine drafts are news only (a DB CHECK). Rows are never deleted.
//!
//! Tables start with `desk_`, migrations are additive, routes mount under `/p/desk`.
//! Disabled means inert; disabling never deletes data.

pub mod checklist;
mod desk;
mod edit;
pub mod error;
mod flow;
pub mod links;
pub mod lock;
pub mod model;
mod ports;
pub mod text;
mod tx;
pub mod view;
pub mod web;
mod web_act;

use std::fmt;
use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use checklist::Check;
pub use desk::Desk;
pub use error::{Error, Result};
pub use links::{Link, Minted};
pub use lock::Lock;
pub use model::{Action, Edit, Kind, Origin, State, Story, Transition, TRANSITIONS};
pub use ports::{Can, Clock, Ports};
pub use view::{Row, Viewed};
pub use web::{Caller, Gate};

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct DeskPlugin {
    wired: Option<(Desk, Arc<dyn Gate>)>,
}

impl DeskPlugin {
    /// The plugin over `desk`, its routes behind the host's `gate`.
    pub fn new(desk: Desk, gate: Arc<dyn Gate>) -> Self {
        Self {
            wired: Some((desk, gate)),
        }
    }
}

impl fmt::Debug for DeskPlugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeskPlugin").finish_non_exhaustive()
    }
}

impl Plugin for DeskPlugin {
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
        let r = Router::new().route("/ping", get(|| async { "desk ok" }));
        Some(match &self.wired {
            Some((d, g)) => r.merge(web::router(d.clone(), g.clone())),
            None => r,
        })
    }
}
