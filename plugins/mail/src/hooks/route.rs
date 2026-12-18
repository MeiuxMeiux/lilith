//! The hook router: method/kind checks, rate limit, capped body, then the host runner.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{to_bytes, Body};
use axum::extract::{Path, Request, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Router;

use super::{Call, Kind, Reply, Runner};

/// Fixed-window rate limit shared by every hook route of one plugin instance.
#[derive(Debug)]
pub struct Window {
    max: u32,
    per: Duration,
    state: Mutex<(Instant, u32)>,
}

impl Window {
    pub fn new(max: u32, per: Duration) -> Self {
        Self {
            max,
            per,
            state: Mutex::new((Instant::now(), 0)),
        }
    }

    /// Count one request; false once the window is full.
    pub fn admit(&self) -> bool {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if s.0.elapsed() >= self.per {
            *s = (Instant::now(), 0);
        }
        s.1 += 1;
        s.1 <= self.max
    }
}

impl Default for Window {
    /// 300 hook calls per minute.
    fn default() -> Self {
        Self::new(300, Duration::from_secs(60))
    }
}

#[derive(Clone)]
struct St {
    run: Option<Runner>,
    lim: Arc<Window>,
}

/// Routes for the plugin router; `run = None` makes every hook a 404.
pub fn router(run: Option<Runner>, lim: Arc<Window>) -> Router {
    Router::new()
        .route("/hooks/{secret}/{kind}", any(hook))
        // Same handler path as a refused hook, so every 404 is byte-identical.
        .fallback(|| async { not_found() })
        .with_state(St { run, lim })
}

fn not_found() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

async fn hook(State(st): State<St>, Path(p): Path<(String, String)>, req: Request) -> Response {
    let (secret, kind) = p;
    let (Some(run), Some(kind)) = (st.run, Kind::parse(&kind)) else {
        return not_found();
    };
    if req.method() != Method::POST {
        return not_found();
    }
    // Secret first: a caller without it charges no window and sends no body we read.
    let probe = Call {
        secret: secret.clone(),
        kind: Kind::Probe,
        body: Vec::new(),
    };
    match run(probe) {
        Reply::Accepted => {}
        Reply::Failed => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Reply::NotFound | Reply::BadRequest => return not_found(),
    }
    if !st.lim.admit() {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let body: Body = req.into_body();
    let Ok(bytes) = to_bytes(body, kind.cap()).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let call = Call {
        secret,
        kind,
        body: bytes.to_vec(),
    };
    match run(call) {
        Reply::Accepted => StatusCode::OK.into_response(),
        Reply::NotFound => not_found(),
        Reply::BadRequest => StatusCode::BAD_REQUEST.into_response(),
        Reply::Failed => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
