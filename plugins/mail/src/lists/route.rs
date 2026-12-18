//! Public list routes (no session): `GET|POST /lists/confirm/{token}` ([`super::confirm_page`]),
//! `POST /lists/unsubscribe/{token}` (RFC 8058 one-click), `GET /lists/export/{token}`.
//! A GET never unsubscribes (link scanners prefetch). Unwired = 404 (inert).
//! W3-06b adds `GET|POST /lists/subscribe` ([`super::form`]).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_sdk::caps::Ctx;

use super::{ListError, Lists, Source};
use crate::hooks::Window;

/// Which public action was called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Read-only opt-in check (the confirm page's GET): never changes a row.
    Check,
    Confirm,
    Unsubscribe,
    Export,
    /// Public subscribe form post; `token` carries the posted form body.
    Subscribe,
}

/// One public list request, as the route hands it to the host runner.
#[derive(Clone, PartialEq, Eq)]
pub struct Call {
    pub action: Action,
    /// The path token, or the form body for [`Action::Subscribe`].
    pub token: String,
    /// Peer address when the host serves with connect info; only its keyed hash is kept.
    pub ip: Option<String>,
}

impl std::fmt::Debug for Call {
    // Tokens are never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Call")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}

/// What the route answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Done,
    /// Export body (JSON).
    Json(String),
    /// Bad, expired or used token.
    Refused,
    Failed,
}

/// Host-side runner: normally [`handle`].
pub type Runner = Arc<dyn Fn(Call) -> Reply + Send + Sync>;

/// Apply one call. A repeated unsubscribe is `Done` (idempotent).
pub fn handle<H>(lists: &Lists<'_>, ctx: &Ctx<'_, H>, call: &Call, now_ms: i64) -> Reply {
    let ip = call.ip.as_deref();
    let r = match call.action {
        Action::Check => return super::confirm_page::check(ctx, &call.token, now_ms),
        Action::Confirm => match lists.confirm(ctx, &call.token, ip, now_ms) {
            // A repeat press on a link that already confirmed answers the same page.
            Err(ListError::Used) => return super::confirm_page::check(ctx, &call.token, now_ms),
            r => r.map(|_| Reply::Done),
        },
        Action::Unsubscribe => lists
            .unsubscribe(ctx, &call.token, (Source::OneClick, ip), now_ms)
            .map(|_| Reply::Done),
        Action::Export => lists
            .export(ctx, &call.token, ip, now_ms)
            .map(|e| Reply::Json(e.to_json())),
        Action::Subscribe => return super::signup::signup(lists, ctx, &call.token, ip, now_ms),
    };
    match r {
        Ok(reply) => reply,
        Err(ListError::BadToken | ListError::Expired | ListError::Used) => Reply::Refused,
        Err(_) => Reply::Failed,
    }
}

#[derive(Clone)]
pub(super) struct St {
    pub(super) run: Option<Runner>,
    pub(super) lim: Arc<Window>,
    pub(super) product: Option<Arc<str>>,
}

/// Add the list routes (wired by `m`) to the plugin router (which has its 404 fallback).
pub fn mount(r: Router, m: &crate::Mail) -> Router {
    let (run, lim, product) = (m.lists.clone(), m.limit.clone(), m.product.clone());
    let st = St { run, lim, product };
    let r = super::form::mount(r, st.clone());
    let r = super::confirm_page::mount(r, st.clone());
    r.route(
        "/lists/unsubscribe/{token}",
        post(unsub).with_state(st.clone()),
    )
    .route("/lists/export/{token}", get(export).with_state(st))
}

async fn unsub(State(st): State<St>, Path(t): Path<String>, req: Request) -> Response {
    run(st, Action::Unsubscribe, t, &req)
}

async fn export(State(st): State<St>, Path(t): Path<String>, req: Request) -> Response {
    run(st, Action::Export, t, &req)
}

/// Unwired = 404, over the rate window = 429, else the runner's reply.
pub(super) fn dispatch(
    st: &St,
    action: Action,
    token: String,
    req: &Request,
) -> Result<Reply, StatusCode> {
    let Some(run) = &st.run else {
        return Err(StatusCode::NOT_FOUND);
    };
    if !st.lim.admit() {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    Ok(run(Call { action, token, ip }))
}

fn run(st: St, action: Action, token: String, req: &Request) -> Response {
    let reply = match dispatch(&st, action, token, req) {
        Ok(r) => r,
        Err(code) => return code.into_response(),
    };
    match reply {
        Reply::Done => (StatusCode::OK, "ok").into_response(),
        Reply::Json(body) => ([(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Reply::Refused => (StatusCode::GONE, "link expired or invalid").into_response(),
        Reply::Failed => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
