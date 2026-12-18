//! The tail of [`crate::app`] (split from lib.rs at its line cap): kernel HTTP options,
//! the upload ceiling, and the public site as the fallback for unmatched routes.

use axum::extract::Request;
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::Response;
use axum::Router;
use lilith_auth::session::{Session, CSRF_HEADER};
use lilith_kernel::http::{self, HttpOptions};

use crate::{fonts, wire, Booted};

/// A rotated session hands the page its fresh CSRF token (the shell reads this header).
pub(crate) async fn fresh_csrf(req: Request, next: Next) -> Response {
    let fresh = req
        .extensions()
        .get::<Session>()
        .and_then(|s| s.rotated.as_ref().map(|i| i.csrf.clone()));
    let mut res = next.run(req).await;
    if let Some(v) = fresh.and_then(|t| HeaderValue::from_str(&t).ok()) {
        res.headers_mut().entry(CSRF_HEADER).or_insert(v);
    }
    res
}

/// The public site when built and wired (`Err` = off).
#[cfg(feature = "content")]
pub type Site = Result<std::sync::Arc<crate::site::Site>, ()>;
/// No content feature: no site.
#[cfg(not(feature = "content"))]
pub type Site = Result<(), ()>;

/// Wrap `routes` in the kernel layers; the site (if any) answers what nothing matched.
pub fn finish(b: &Booted, routes: Router, site: Site) -> Router {
    let mut opts = HttpOptions::from_config(&b.loaded.config);
    // Uploads (packs, fonts, ticket shots) raise their own route limit; the ceiling admits
    // the largest.
    opts.upload_limit = fonts::BODY_LIMIT
        .max(lilith_kernel::packs::MAX_ARCHIVE)
        .max(wire::tickets_gate::UPLOAD);
    // W1-11: the public site answers whatever no route above matched (no session layer).
    #[cfg(feature = "content")]
    let dressing = site.as_ref().ok().cloned(); // OH-08c
    #[cfg(feature = "content")]
    let (inner, mem) = match site {
        Ok(s) => {
            let mem = s.assets();
            (
                http::with_layers_fallback(routes, crate::site::router(s), &opts),
                mem,
            )
        }
        Err(()) => (http::with_layers(routes, &opts), Default::default()),
    };
    #[cfg(not(feature = "content"))]
    let (inner, mem) = {
        let _ = site;
        (http::with_layers(routes, &opts), Default::default())
    };
    let app = http::app_with_assets(&opts, mem).fallback_service(inner);
    #[cfg(feature = "content")] // OH-08c: the subscribe page wears the site chrome
    let app = match dressing {
        Some(s) => crate::site::subscribe::wrap(s, app),
        None => app,
    };
    let app = wire::visits::wrap(b, app); // OH-02: count hook (no-op without `visits`)
    #[cfg(feature = "curtain")] // DS-22: coming-soon mode wraps everything
    let app = wire::curtain::wrap(b, app);
    app
}
