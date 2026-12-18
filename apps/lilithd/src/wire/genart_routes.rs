//! G9-MOUNT genart admin API, always routed so `perms::ROUTES` holds one table. With
//! `--features genart` (OFF by default) the handlers live in [`super::genart_mount`];
//! without it, or with the plugin disabled, every path answers 404 `genart_off`.
//! - POST /admin/api/genart/local: the free path (G9-04), a PNG at $0, no ledger row.
//! - POST /admin/api/genart/generate: the paid path; refused with the raise hint while
//!   `<product>.art` has no cap. Nothing is sent, held or created by this route.

use axum::Router;

/// Plugin id (table prefix, permission namespace, gate key).
pub const ID: &str = "genart";
/// The live permission both routes check.
pub const USE: &str = "genart.use";

/// The genart admin routes (merged under the session layer).
#[cfg(feature = "genart")]
pub fn routes(b: &crate::Booted) -> Router {
    use axum::routing::post;
    let base = "/admin/api/genart";
    Router::new()
        .route(&format!("{base}/local"), post(super::genart_mount::local))
        .route(
            &format!("{base}/generate"),
            post(super::genart_mount::generate),
        )
        .with_state(b.state.clone())
}

/// The genart admin routes; without the feature, 404 stubs.
#[cfg(not(feature = "genart"))]
pub fn routes(_: &crate::Booted) -> Router {
    use axum::routing::post;
    async fn off() -> axum::response::Response {
        crate::state::err(axum::http::StatusCode::NOT_FOUND, "genart_off")
    }
    let base = "/admin/api/genart";
    Router::new()
        .route(&format!("{base}/local"), post(off))
        .route(&format!("{base}/generate"), post(off))
}
