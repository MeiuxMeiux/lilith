//! HTTP shell (card K1-05): the axum app every product serves from.
//! Every response carries strict security headers ([`headers`]) and an `x-request-id`
//! ([`reqid`]). Request bodies are capped (default 1 MiB, 413 above it). Static assets
//! are served only under content-hashed names, immutable-cached ([`assets`]). This
//! module makes no outbound HTTP; that is `lilith-egress` alone.

mod assets;
mod headers;
mod reqid;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_assets;
#[cfg(test)]
mod tests_limit;
#[cfg(test)]
use tests::assert_secure;

use crate::config::Config;
use axum::extract::DefaultBodyLimit;
use axum::{http::header, response::IntoResponse, routing::get, Router};
use std::{future::Future, io, net::SocketAddr, path::PathBuf};
use tower_http::limit::RequestBodyLimitLayer;

pub use assets::{is_hashed_name, MemAssets};
pub use headers::{FrameAncestors, ScriptEval, CSP, HSTS, PERMISSIONS_POLICY, SCRIPT_EVAL};
pub use headers::{FrameSrc, ScriptSrc, SiteSrc};
pub use reqid::REQUEST_ID;

/// Default request body cap: 1 MiB.
pub const DEFAULT_BODY_LIMIT: usize = 1024 * 1024;

/// Shell settings derived from the product config; adjust fields before [`app`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpOptions {
    /// Product slug, reported by `/version`.
    pub slug: String,
    /// Default largest request body in bytes for extractors (`Bytes`, `Json`, ...);
    /// larger bodies get 413. A route raises it with `DefaultBodyLimit::max(n)`.
    pub body_limit: usize,
    /// Hard ceiling checked before routing (413 above it); the most a route may raise to.
    pub upload_limit: usize,
    /// Directory of built, content-hashed assets served under `/assets/`; `None` serves none.
    pub assets_dir: Option<PathBuf>,
}

impl HttpOptions {
    /// Defaults for a product: 1 MiB body cap, no asset directory.
    pub fn from_config(cfg: &Config) -> Self {
        Self {
            slug: cfg.slug.clone(),
            body_limit: DEFAULT_BODY_LIMIT,
            upload_limit: DEFAULT_BODY_LIMIT,
            assets_dir: None,
        }
    }
}

/// Build the app: `/healthz`, `/version`, `/assets/{file}`, plus the outer layers.
/// Products merge their own routes with [`with_layers`] applied last.
pub fn app(opts: &HttpOptions) -> Router {
    app_with_assets(opts, MemAssets::new())
}

/// [`app`] plus generated files served under `/assets/` (same hashed-name rule).
pub fn app_with_assets(opts: &HttpOptions, mem: MemAssets) -> Router {
    let version = version_body(&opts.slug);
    let routes = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route(
            "/version",
            get(move || async move { ([(header::CONTENT_TYPE, "application/json")], version) }),
        )
        .merge(assets::router(opts.assets_dir.clone(), mem));
    with_layers(routes, opts)
}

/// Wrap any router in the shell layers: body cap, request id, security headers.
/// Headers are outermost so they also cover 404, 405 and 413 responses.
pub fn with_layers(routes: Router, opts: &HttpOptions) -> Router {
    layered(
        routes.fallback(|| async { axum::http::StatusCode::NOT_FOUND.into_response() }),
        opts,
    )
}

/// [`with_layers`], but requests no route matched go to `fallback` (a public site)
/// instead of a bare 404; the same shell layers cover it.
pub fn with_layers_fallback(routes: Router, fallback: Router, opts: &HttpOptions) -> Router {
    layered(routes.fallback_service(fallback), opts)
}

fn layered(routes: Router, opts: &HttpOptions) -> Router {
    routes
        .layer(DefaultBodyLimit::max(opts.body_limit))
        .layer(RequestBodyLimitLayer::new(
            opts.upload_limit.max(opts.body_limit),
        ))
        .layer(axum::middleware::from_fn(reqid::layer))
        .layer(axum::middleware::map_response(headers::apply))
}

/// The `/version` body. The slug is validated by the config loader (a-z, 0-9, -),
/// so it needs no JSON escaping.
fn version_body(slug: &str) -> String {
    format!(
        "{{\"product\":\"{slug}\",\"version\":\"{}\",\"plugin_api\":{}}}",
        env!("CARGO_PKG_VERSION"),
        crate::PLUGIN_API
    )
}

/// Serve `app` on `listener` until `shutdown` resolves, then drain in-flight requests.
/// Handlers see the peer as `ConnectInfo<SocketAddr>` (rate limits key on it).
pub async fn serve<F>(listener: tokio::net::TcpListener, app: Router, shutdown: F) -> io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await
}

/// Resolves on Ctrl-C or SIGTERM: the default shutdown trigger for [`serve`].
pub async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let term = async {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => tracing::info!("shutdown: ctrl-c"),
        () = term => tracing::info!("shutdown: sigterm"),
    }
}
