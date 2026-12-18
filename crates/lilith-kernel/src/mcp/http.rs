//! HTTP transport: one `POST /mcp` route over the same `Server::handle` core as stdio.
//!
//! - Auth: `Authorization: Bearer lat_...` agent token only, verified live before the
//!   body is handled; cookies are never read (a cookie-only request is a 401).
//! - Body capped at `rpc::MAX_LINE` (413), one JSON-RPC message per request.
//! - Rate limited per IP by the K1-09 [`RateLimit`] layer and per token by the
//!   [`Guard`] budget (429 + `Retry-After`); refusals land on the audit chain as
//!   bounded `mcp.refused` summaries; every call row carries request id + IP hash.
//! - No CORS: no preflight answer, no `Access-Control-*` headers, and any request
//!   carrying an `Origin` header (a browser) is refused with 403.
//! - Mount the result with `http::with_layers` (headers, request id, shell body cap):
//!   it is a route on the kernel shell, not a new listener.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{header, Extensions, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use lilith_mcp::{from_auth_header, rpc, Server, Zeroizing};
use tower_http::limit::RequestBodyLimitLayer;

use super::guard::Guard;
use super::reply::{internal, request_id, too_many, unauthorized};
use crate::http::REQUEST_ID;
use crate::limits::RateLimit;

/// Path of the MCP endpoint.
pub const PATH: &str = "/mcp";

/// Builds the server for one request from the presented token (registry, store,
/// agents and audit are the host's; the closure clones them).
pub type MakeServer = Arc<dyn Fn(Zeroizing<String>) -> Server + Send + Sync>;

type St = (MakeServer, Arc<Guard>);

/// `POST /mcp`, rate limited, budgeted and body capped. Wrap in `http::with_layers`.
pub fn router(make: MakeServer, limit: &RateLimit, guard: Arc<Guard>) -> Router {
    let routes = Router::new()
        .route(PATH, post(handle))
        .layer(RequestBodyLimitLayer::new(rpc::MAX_LINE))
        .with_state((make, guard));
    limit.apply(routes)
}

async fn handle(
    State((make, guard)): State<St>,
    ext: Extensions,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if headers.contains_key(header::ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ip = guard.ip_hash(ext.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip()));
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(from_auth_header)
        .map(|t| Zeroizing::new(t.to_string()));
    let Some(token) = token else {
        refuse(&guard, "missing", None, &ip).await;
        return unauthorized();
    };
    if let Err(ms) = guard.spend(&token) {
        refuse(&guard, "budget", Some(token), &ip).await;
        return too_many(ms);
    }
    let request = headers
        .get(REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .map(request_id);
    let rid = request
        .clone()
        .unwrap_or_else(|| lilith_store::Ulid::new().to_string());
    let (req, rid2) = (Some(rid.clone()), rid.clone());
    let work = tokio::task::spawn_blocking(move || {
        let server = make(token.clone()).with_origin(req, Some(ip.clone()));
        let line = std::str::from_utf8(&body).map_or("\u{0}", str::trim);
        match server.authenticated_for(line) {
            Ok(true) => {}
            Ok(false) => {
                note(&guard, "unauthorized", Some(&token), &ip);
                return Err(StatusCode::UNAUTHORIZED);
            }
            Err(e) => {
                tracing::error!(request = %rid2, detail = %e, "mcp: auth store error");
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            }
        }
        Ok(server.handle(line))
    });
    match work.await {
        Ok(Ok(Some(reply))) => {
            ([(header::CONTENT_TYPE, "application/json")], reply).into_response()
        }
        Ok(Ok(None)) => StatusCode::ACCEPTED.into_response(),
        Ok(Err(StatusCode::UNAUTHORIZED)) => unauthorized(),
        Ok(Err(_)) => internal(&rid),
        Err(e) => {
            tracing::error!(request = %rid, detail = %e, "mcp: request task failed");
            internal(&rid)
        }
    }
}

/// Note a refusal off the async runtime (it may append to the audit chain).
async fn refuse(
    guard: &Arc<Guard>,
    reason: &'static str,
    token: Option<Zeroizing<String>>,
    ip: &str,
) {
    let (g, ip) = (guard.clone(), ip.to_string());
    let _ = tokio::task::spawn_blocking(move || {
        note(&g, reason, token.as_deref().map(String::as_str), &ip)
    })
    .await;
}

/// A failed refusal append is logged, never turned into a different answer.
fn note(guard: &Guard, reason: &'static str, token: Option<&str>, ip: &str) {
    if let Err(e) = guard.refused(reason, token, ip) {
        tracing::warn!(error = %e, "mcp: refusal not audited");
    }
}
