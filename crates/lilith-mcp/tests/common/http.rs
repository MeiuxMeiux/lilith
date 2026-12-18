//! HTTP helpers: the MCP route on the kernel shell and an in-process POST.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use lilith_kernel::http::{with_layers, HttpOptions, DEFAULT_BODY_LIMIT};
use lilith_kernel::limits::{Limit, ManualClock, RateLimit, Salt};
use lilith_kernel::mcp::{http, Guard, KernelAudit};
use lilith_mcp::Server;
use tower::ServiceExt;

use super::host::HostRig;
use super::Quiet;

pub fn app(h: &HostRig, burst: u32) -> Router {
    let clock = Arc::new(ManualClock::at(1));
    app_with(h, burst, burst, clock)
}

/// The route with a per-IP `burst` and a per-token `budget` (both barely refill).
pub fn app_with(h: &HostRig, burst: u32, budget: u32, clock: Arc<ManualClock>) -> Router {
    let (reg, store, agents) = (h.registry(), h.rig.store.clone(), h.rig.agents.clone());
    let make: http::MakeServer = Arc::new(move |tok| {
        let audit = Box::new(KernelAudit(store.clone()));
        Server::new(
            reg.clone(),
            store.clone(),
            agents.clone(),
            Box::new(Quiet),
            audit,
            tok,
        )
    });
    let limit = Limit {
        burst,
        per_sec: 0.001,
    };
    let rl = RateLimit::new(Salt::generate(), clock.clone(), limit, 64);
    #[rustfmt::skip]
    let budget = Limit { burst: budget, per_sec: 0.001 };
    let guard = Arc::new(Guard::new(
        h.rig.store.clone(),
        Salt::generate(),
        clock,
        budget,
    ));
    #[rustfmt::skip]
    let opts = HttpOptions { slug: "nocturne".into(), body_limit: DEFAULT_BODY_LIMIT, upload_limit: DEFAULT_BODY_LIMIT, assets_dir: None };
    with_layers(http::router(make, &rl, guard), &opts)
}

pub const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

pub async fn post(
    app: &Router,
    headers: &[(header::HeaderName, &str)],
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let (st, _, body) = send(app, headers, body).await;
    (st, body)
}

/// Status and `Retry-After` of one POST.
pub async fn post_full(
    app: &Router,
    headers: &[(header::HeaderName, &str)],
    body: Vec<u8>,
) -> (StatusCode, Option<String>) {
    let (st, retry, _) = send(app, headers, body).await;
    (st, retry)
}

async fn send(
    app: &Router,
    headers: &[(header::HeaderName, &str)],
    body: Vec<u8>,
) -> (StatusCode, Option<String>, Vec<u8>) {
    let mut b = Request::post(http::PATH);
    for (k, v) in headers {
        b = b.header(k, *v);
    }
    let mut req = b
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap();
    let addr: SocketAddr = "192.0.2.7:4000".parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let retry = res
        .headers()
        .get(header::RETRY_AFTER)
        .map(|v| v.to_str().unwrap().to_string());
    let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, retry, body)
}

pub fn bearer(t: &str) -> String {
    format!("Bearer {t}")
}
