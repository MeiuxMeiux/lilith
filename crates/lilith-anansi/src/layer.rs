//! The axum layer: step 1 (size cap), the judgement, then step 7 (outcome), with every
//! answer on a guarded route padded to the policy's `pad_ms`. Only POSTs to a route
//! listed in the policy set are judged; everything else passes through untouched.

use crate::{guard::Outcome, Anansi, Kind, Policy};
use axum::{
    body::{to_bytes, Body},
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{from_fn_with_state, Next},
    response::{IntoResponse, Response},
    Router,
};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::time::{sleep_until, Instant};

impl Anansi {
    /// Mount on `router`'s routes. Serve with `into_make_service_with_connect_info` so
    /// the peer address is known; without it every client shares one bucket (fails closed).
    pub fn apply(&self, router: Router) -> Router {
        router.layer(from_fn_with_state(self.clone(), guard))
    }
}

async fn guard(State(a): State<Anansi>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let pad = match a.0.routes.get(&path) {
        Some(r) if req.method() == Method::POST => Duration::from_millis(r.policy.pad_ms),
        _ => return next.run(req).await,
    };
    let start = Instant::now();
    let res = decide(&a, &path, req, next).await;
    sleep_until(start + pad).await;
    res
}

async fn decide(a: &Anansi, path: &str, req: Request, next: Next) -> Response {
    let Some(policy) = a.0.routes.get(path).map(|r| &r.policy) else {
        return next.run(req).await;
    };
    let (parts, body) = req.into_parts();
    // 1. size cap.
    let Ok(bytes) = to_bytes(body, policy.max_bytes).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    // An auth body is JSON: never parsed as a form, never scored.
    let fields: Vec<(String, String)> = match policy.kind {
        Kind::Form => form_urlencoded::parse(&bytes).into_owned().collect(),
        Kind::Auth => Vec::new(),
    };
    // Every XFF line joined (the one reader): a hop on a second line is never skipped.
    let forwarded = lilith_kernel::limits::forwarded(&parts.headers);
    let client = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| {
            a.0.proxies.client(c.0.ip(), forwarded.as_deref())
        });
    // 2..6, then 7. outcome.
    match a.judge(path, &fields, client) {
        None => {
            next.run(Request::from_parts(parts, Body::from(bytes)))
                .await
        }
        Some(Outcome::Pass(v)) => {
            let mut req = Request::from_parts(parts, Body::from(bytes));
            req.extensions_mut().insert(v);
            next.run(req).await
        }
        Some(Outcome::Hold(s)) => {
            let reason = if s.blocked { "blocklist" } else { "score" };
            let now = a.0.clock.now_ms();
            match a
                .0
                .held
                .hold(path, s.verdict, s.points, reason, &bytes, now)
            {
                Ok(_) => fake_success(policy),
                // Never drop silently: if the inbox cannot keep it, say so.
                Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
            }
        }
        Some(Outcome::Fake) => fake_success(policy),
        Some(Outcome::Limited(ms)) => {
            let secs = ms.div_ceil(1000).max(1);
            let mut res = StatusCode::TOO_MANY_REQUESTS.into_response();
            if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, v);
            }
            res
        }
    }
}

/// The success the handler would give: same status, type and body.
fn fake_success(p: &Policy) -> Response {
    let status = StatusCode::from_u16(p.success_status).unwrap_or(StatusCode::OK);
    let mut res = (status, p.success_body.clone()).into_response();
    if let Ok(v) = HeaderValue::from_str(&p.success_type) {
        res.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    res
}
