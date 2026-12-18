//! W5-09b: `/admin/a2p`, the server-rendered A2P 10DLC wizard screen over the W5-09
//! library (`lilith_plugin_sms::A2p`). Step list, each plan's dry run (endpoint, payload
//! preview without the pinned account, cost line), approve and submit as plain forms
//! (hidden CSRF field, live `sms.manage`, 5-minute step-up checked on the server), the
//! `sms.a2p_*` audit rows, and a visible "$0 cap" notice while live submission is off.
//! No inline script or style; native buttons only (no select/checkbox/radio).
//!
//! Always mounted so the route table is one list: without feature `sms`, or with the
//! plugin disabled, every path is 404. Plans are created through the plugin's JSON API
//! (`POST /p/sms/admin/a2p/plan`); this screen reviews, approves and submits them.

#[cfg(feature = "sms")]
use axum::http::header;
#[cfg(feature = "sms")]
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

#[cfg(feature = "sms")]
#[path = "sms_wizard_form.rs"]
mod form;
#[cfg(feature = "sms")]
#[path = "sms_wizard_live.rs"]
mod live;
#[cfg(feature = "sms")]
#[path = "sms_wizard_page.rs"]
mod page;
#[cfg(feature = "sms")]
#[path = "sms_wizard_say.rs"]
mod say;

/// The screen.
pub const PAGE: &str = "/admin/a2p";
#[cfg(feature = "sms")]
const CSS: &str = include_str!("sms_wizard.css");

/// The routes over lilithd's state; the A2P provider is the SMS host's (none wired yet).
#[cfg(feature = "sms")]
pub fn routes(app: AppState) -> Router {
    routes_with(app, None)
}

/// As [`routes`] with an explicit provider (tests pass the fake one).
#[cfg(feature = "sms")]
pub fn routes_with(
    app: AppState,
    provider: Option<std::sync::Arc<dyn lilith_plugin_sms::A2pProvider>>,
) -> Router {
    let st = live::St { app, provider };
    Router::new()
        .route(PAGE, get(live::page))
        .route("/admin/a2p/approve", post(form::approve))
        .route("/admin/a2p/run", post(form::run))
        .route("/admin/a2p/style.css", get(css))
        .with_state(st)
}

/// Feature `sms` off: the same paths, all 404.
#[cfg(not(feature = "sms"))]
pub fn routes(_: AppState) -> Router {
    let off = || async { axum::http::StatusCode::NOT_FOUND };
    Router::new()
        .route(PAGE, get(off))
        .route("/admin/a2p/approve", post(off))
        .route("/admin/a2p/run", post(off))
        .route("/admin/a2p/style.css", get(off))
}

#[cfg(feature = "sms")]
async fn css() -> Response {
    let h = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (h, CSS).into_response()
}
