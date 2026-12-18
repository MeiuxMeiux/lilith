//! REL-18 client portal home. `GET /account` is a site page (site chrome, the visitor's look)
//! mounting the `portal-home` island; `GET /admin/api/account/portal` lists what enabled
//! plugins offer this user, from their `[[portal]]` manifest entries, each `perm` checked live
//! in the database on every request (never cached, never in a token). Signed out: 401.

mod entries;
mod home;

use axum::routing::get;
use axum::Router;

use crate::state::AppState;
use crate::wire::pages::SiteRef;

pub use entries::for_user;

/// The portal home page path.
pub const PATH: &str = "/account";
/// The portal entries API.
pub const API: &str = "/admin/api/account/portal";

/// The page and its API.
#[derive(Clone)]
pub(crate) struct Portal {
    pub(crate) st: AppState,
    pub(crate) site: SiteRef,
}

/// Both routes, stateful.
pub fn routes(st: AppState, site: SiteRef) -> Router {
    Router::new()
        .route(PATH, get(home::page))
        .route(API, get(home::api))
        .with_state(Portal { st, site })
}
