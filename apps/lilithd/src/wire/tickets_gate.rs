//! W7-05b feature glue, always compiled: with `--features tickets` the plugin
//! ([`tickets`]), its staff API and its upload ceiling; without it the staff paths still
//! route but every one answers 404 `tickets_off` (so `perms::ROUTES` holds one table and
//! other methods stay 405), `/p/tickets/*` is absent and the ceiling is unchanged.

use axum::Router;

#[cfg(feature = "tickets")]
#[path = "tickets.rs"]
pub mod tickets;

/// Body ceiling the report form needs (three screenshots); 0 = no claim.
#[cfg(feature = "tickets")]
pub const UPLOAD: usize = lilith_plugin_tickets::web::BODY_LIMIT;
#[cfg(not(feature = "tickets"))]
pub const UPLOAD: usize = 0;

/// The staff routes (merged under the session layer); without the feature, 404 stubs.
#[cfg(feature = "tickets")]
pub fn routes(b: &crate::Booted) -> Router {
    tickets::admin::routes(b)
}

/// The staff routes (merged under the session layer); without the feature, 404 stubs.
#[cfg(not(feature = "tickets"))]
pub fn routes(_: &crate::Booted) -> Router {
    use axum::routing::{get, post};
    async fn off() -> axum::response::Response {
        crate::state::err(axum::http::StatusCode::NOT_FOUND, "tickets_off")
    }
    let one = "/admin/api/tickets/{id}";
    Router::new()
        .route("/admin/api/tickets", get(off))
        .route(one, get(off))
        .route(&format!("{one}/shots/{{shot}}"), get(off))
        .route(&format!("{one}/status"), post(off))
        .route(&format!("{one}/comments"), post(off))
        .route(&format!("{one}/hide"), post(off))
        .route(&format!("{one}/roadmap"), post(off))
}
