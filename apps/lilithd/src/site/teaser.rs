//! UI review 2026-12-15 #3/#5: the curtain layer marks the teaser request it forwards;
//! the site renders that page bare (no nav, footer page links or report link), since
//! under the curtain every one of them leads back to the teaser.

use axum::extract::Request;

/// Whether `req` is the curtain's forwarded teaser request.
#[cfg(feature = "curtain")]
pub(super) fn bare(req: &Request) -> bool {
    let teaser = req
        .extensions()
        .get::<lilith_plugin_curtain::layer::Teaser>();
    teaser.is_some()
}

/// Without the curtain there is no teaser.
#[cfg(not(feature = "curtain"))]
pub(super) fn bare(_: &Request) -> bool {
    false
}
