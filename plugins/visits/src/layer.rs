//! The count hook: an axum middleware around the whole app. It runs the request first,
//! then (status and type known) classifies it and offers the hit to the [`Counter`];
//! the answer is returned untouched and never waits on a write.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;

use crate::{classify, Counter};

/// Host checks that need sessions or other plugins, read live per request.
pub trait Watch: Send + Sync {
    /// Is the plugin enabled (disabled = nothing counted)?
    fn on(&self) -> bool;
    /// Should this request never count: a signed-in staff session, a preview-link
    /// session, or a curtained site?
    fn skip(&self, head: &HeaderMap) -> bool;
}

/// The middleware state.
#[derive(Clone)]
pub struct Hook {
    pub counter: Counter,
    pub watch: Arc<dyn Watch>,
}

impl std::fmt::Debug for Hook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hook")
    }
}

/// `axum::middleware::from_fn_with_state(hook, visits::layer::count)`.
pub async fn count(State(hook): State<Hook>, req: Request, next: Next) -> Response {
    if req.method() != Method::GET || !hook.watch.on() {
        return next.run(req).await;
    }
    let path = req.uri().path().to_string();
    let head = req.headers().clone();
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string())
        .unwrap_or_default();
    let res = next.run(req).await;
    let ctype = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let hit = classify(&Method::GET, &path, &head, res.status().as_u16(), ctype);
    if let Some(mut hit) = hit.filter(|_| !hook.watch.skip(&head)) {
        hit.ip = ip;
        let _ = hook.counter.offer(hit); // full = dropped, by design
    }
    res
}
