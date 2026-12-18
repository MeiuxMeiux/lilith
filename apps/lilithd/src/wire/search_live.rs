//! OH-35 public search follows admin writes: after every successful admin pages write
//! (status, blocks, restore, cover, meta, post) the content FTS index is synced at once
//! ([`Discover::sync`], incremental, re-reads visibility), so a page published through
//! the admin is findable on `/p/content/search` without a rebuild and without waiting for
//! the `content.publish` tick (which still syncs after scheduled publishes and MCP
//! status changes). Content off = no pass. Search re-checks visibility either way.

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::{from_fn, Next};
use axum::Router;
use lilith_plugin_content::discover::{Base, Cfg, Discover};
use lilith_plugin_content::tree::system_clock;

/// `r` with the search resync layer (no layer if the origin does not parse).
pub fn wrap(b: &crate::Booted, r: Router) -> Router {
    let app = b.state.clone();
    let Ok(base) = Base::parse(&app.origin.to_ascii_lowercase()) else {
        tracing::error!("search live: origin does not parse; pages writes won't resync");
        return r;
    };
    let disc = Discover::new(
        app.store.clone(),
        system_clock(),
        Cfg::new(base, &app.product),
    );
    r.layer(from_fn(move |req: Request, next: Next| {
        let (disc, app) = (disc.clone(), app.clone());
        async move {
            let write = req.method() != Method::GET;
            let res = next.run(req).await;
            let on = app.plugins.is_enabled("content").unwrap_or(false);
            if write && on && res.status().is_success() {
                if let Err(e) = disc.sync() {
                    tracing::warn!(error = %e, "search live: sync failed");
                }
            }
            res
        }
    }))
}
