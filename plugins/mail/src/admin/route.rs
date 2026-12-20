//! Admin routes under the plugin mount. Each request becomes a [`Call`] (operation,
//! credentials, capped body) for the host runner; unwired = 404 (inert).

use std::sync::Arc;

use axum::body::to_bytes;
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;

use super::{Head, Op, Reply};

/// Largest accepted JSON body.
pub const BODY_CAP: usize = 256 * 1024;

/// One admin request as handed to the host runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub op: Op,
    pub head: Head,
    pub body: Vec<u8>,
}

/// Host-side runner: normally [`super::handle`].
pub type Runner = Arc<dyn Fn(Call) -> Reply + Send + Sync>;

/// `<key>=<id>` from a raw query string (pagination cursor, filters).
pub(crate) fn int(q: Option<&str>, key: &str) -> Option<i64> {
    q?.split('&')
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
}

fn before(q: Option<&str>) -> Option<i64> {
    int(q, "before")
}

/// Add the admin routes to the plugin router.
pub fn mount(r: Router, run: Option<Runner>) -> Router {
    let a = Router::new()
        .route(
            "/admin/inbox",
            get(|s: State<St>, RawQuery(q): RawQuery, req: Request| {
                go(
                    s,
                    Op::InboxList {
                        before: before(q.as_deref()),
                    },
                    req,
                )
            }),
        )
        .route(
            "/admin/inbox/{id}",
            get(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::InboxRead(id), req)),
        )
        .route("/admin/outbox", get(|s, req| go(s, Op::Outbox, req)))
        .route("/admin/compose", post(|s, req| go(s, Op::Compose, req)))
        .route("/admin/templates", get(|s, req| go(s, Op::Templates, req)))
        .route("/admin/preview", post(|s, req| go(s, Op::Preview, req)))
        .route(
            "/admin/broadcasts",
            post(|s, req| go(s, Op::BroadcastCreate, req)),
        )
        .route(
            "/admin/broadcasts/{id}/dry-run",
            get(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::DryRun(id), req)),
        )
        .route(
            "/admin/broadcasts/{id}/send",
            post(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::BroadcastSend(id), req)),
        )
        .route(
            "/admin/deliverability",
            get(|s, req| go(s, Op::Deliverability, req)),
        )
        .merge(crate::boxes::route::routes())
        .merge(super::me::routes())
        .merge(super::test_mode::routes())
        .with_state(St(run));
    r.merge(a)
}

#[derive(Clone)]
pub(crate) struct St(Option<Runner>);

fn one(h: &HeaderMap, name: header::HeaderName) -> Option<String> {
    h.get(name).and_then(|v| v.to_str().ok()).map(str::to_owned)
}

fn head(h: &HeaderMap) -> Head {
    let bearer =
        one(h, header::AUTHORIZATION).and_then(|v| v.strip_prefix("Bearer ").map(str::to_owned));
    Head {
        cookie: one(h, header::COOKIE),
        bearer,
        csrf: one(h, header::HeaderName::from_static("x-csrf-token")),
    }
}

pub(crate) async fn go(State(st): State<St>, op: Op, req: Request) -> Response {
    let Some(run) = st.0 else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let head = head(req.headers());
    let Ok(body) = to_bytes(req.into_body(), BODY_CAP).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let r = run(Call {
        op,
        head,
        body: body.to_vec(),
    });
    let code = StatusCode::from_u16(r.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut res = (
        code,
        [(header::CONTENT_TYPE, "application/json")],
        r.body.to_string(),
    )
        .into_response();
    if r.wants_step_up() {
        // Same hint as lilith-auth `Refusal::StepUp`: the shell client prompts, then retries once.
        let hint = header::HeaderValue::from_static(super::reply::STEP_UP_HINT);
        res.headers_mut().insert(header::WWW_AUTHENTICATE, hint);
    }
    res
}
