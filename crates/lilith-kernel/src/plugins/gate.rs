//! Per-request gate, before the plugin's Host runs (BETA-PL-05, deny by default):
//! 1. disabled plugin -> 404, as if absent (live `kernel_plugins` read);
//! 2. a route listed in the manifest's `[routes] public` passes as is;
//! 3. otherwise no [`Caller`] (no live session) -> 401, and a non-GET without a valid
//!    CSRF header -> 403. The Host still checks RBAC, step-up and its own rules.

use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::Router;
use lilith_sdk::Manifest;
use lilith_store::Store;

#[cfg(test)]
#[path = "tests_gate.rs"]
mod tests;

/// The host's verdict on the request's session, put in request extensions by the host's
/// session layer only when a live session was resolved. Absent means anonymous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    /// The `x-csrf-token` header matches this session's token (constant-time compare).
    pub csrf_ok: bool,
}

#[derive(Clone)]
struct Gate {
    store: Store,
    m: Manifest,
}

/// Wrap `routes` (already nested under `/p/<id>`) in the gate for plugin `m`.
pub(crate) fn wrap(routes: Router, store: Store, m: &Manifest) -> Router {
    let g = Gate {
        store,
        m: m.clone(),
    };
    routes.layer(middleware::from_fn_with_state(g, check))
}

async fn check(State(g): State<Gate>, req: Request, next: Next) -> Response {
    let (store, id) = (g.store.clone(), g.m.id.clone());
    let on = tokio::task::spawn_blocking(move || super::state::enabled(&store, &id)).await;
    match on {
        Ok(Ok(true)) => {}
        Ok(Ok(false)) => return StatusCode::NOT_FOUND.into_response(),
        _ => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
    match verdict(&g.m, &req) {
        None => next.run(req).await,
        Some(code) => refuse(code),
    }
}

/// Same shape as lilith-auth's `Refusal`: JSON error, never cached.
fn refuse(code: StatusCode) -> Response {
    let body = match code {
        StatusCode::UNAUTHORIZED => r#"{"error":"sign_in_required"}"#,
        _ => r#"{"error":"csrf"}"#,
    };
    let h = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, h, body).into_response()
}

/// `None` = let the Host run; `Some(code)` = refuse here.
pub(crate) fn verdict(m: &Manifest, req: &Request) -> Option<StatusCode> {
    let prefix = format!("/p/{}", m.id);
    let rest = req.uri().path().strip_prefix(&prefix);
    let rest = rest.filter(|r| r.is_empty() || r.starts_with('/'));
    if rest.is_some_and(|r| m.routes.is_public(req.method().as_str(), r)) {
        return None;
    }
    let Some(caller) = req.extensions().get::<Caller>() else {
        return Some(StatusCode::UNAUTHORIZED);
    };
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    (!safe && !caller.csrf_ok).then_some(StatusCode::FORBIDDEN)
}
