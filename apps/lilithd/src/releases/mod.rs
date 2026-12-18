//! BETA-REL-01b feature glue, always compiled. With `--features releases` (OFF by default)
//! the plugin ([`wired`]: walled `releases_` shelf, files under `<data>/releases/files`)
//! mounts at `/p/releases` and its admin API ([`admin`]) at `/admin/api/releases*`.
//! Without the feature the admin paths still route but answer 404 `releases_off` (so
//! `perms::ROUTES` holds one table); the plugin disabled answers the same.

use axum::Router;

#[cfg(feature = "releases")]
mod admin;
#[cfg(feature = "releases")]
mod codes;
#[cfg(feature = "releases")]
pub mod inbox;
#[cfg(feature = "releases")]
mod stage;
#[cfg(feature = "releases")]
pub mod wired;
#[cfg(feature = "releases")]
mod writes;

/// Plugin id (table prefix, permission namespace, gate key).
pub const ID: &str = "releases";
/// The live permission every admin route checks.
pub const MANAGE: &str = "releases.manage";

/// The admin routes (merged under the session layer).
#[cfg(feature = "releases")]
pub fn routes(b: &crate::Booted) -> Router {
    admin::routes(b)
}

/// The admin routes (merged under the session layer); without the feature, 404 stubs.
#[cfg(not(feature = "releases"))]
pub fn routes(_: &crate::Booted) -> Router {
    use axum::routing::{get, post};
    async fn off() -> axum::response::Response {
        crate::state::err(axum::http::StatusCode::NOT_FOUND, "releases_off")
    }
    let base = "/admin/api/releases";
    Router::new()
        .route(base, get(off))
        .route(&format!("{base}/publish"), post(off))
        .route(&format!("{base}/point"), post(off))
        .route(&format!("{base}/rollback"), post(off))
        .route(&format!("{base}/codes"), post(off))
        .route(&format!("{base}/codes/{{fp}}/revoke"), post(off))
}
