//! LILITH-R3-17: app sign-in through the system browser, over `lilith_auth::app_handoff`.
//! - `POST .../app/start` `{challenge}` (PKCE S256): `{page, expires_ms}`. `page` is a path on
//!   this site with the request token in the fragment (it reaches no log); the app opens it
//!   in the real browser, on the address it already knows.
//! - `POST .../app/approve` `{request, challenge, credential}`: a passkey assertion made for
//!   this call (begun at `/sign-in/begin`). `{redirect}` = the app's fixed link + one-time
//!   code. It issues no browser session and ignores one that rides along.
//! - `POST .../app/redeem` `{code, verifier}`: a normal session (cookie + CSRF), or 401
//!   `bad_code` whatever the reason. Unknown body fields (a `redirect_uri`, say) are 422.
//!
//! All three sit behind the SEC-A7 limiter; starts are also capped per IP in the table.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Json, Router};
use lilith_auth::app_handoff::{AppHandoff, Error, Policy};
use lilith_auth::webauthn::{PublicKeyCredential, SystemClock};
use serde::Deserialize;
use serde_json::json;

use super::{assertion, gate, issued, token, Finish};
use crate::audit::ChainHook;
use crate::state::{err, internal, json as reply, AppState};

/// Rows for `perms::table()`.
pub const ROUTES: &str = "\
GET /admin/app-sign-in public:app sign-in page
POST /admin/api/auth/app/start public:app sign-in start (PKCE challenge, rate-limited)
POST /admin/api/auth/app/approve public:app sign-in approval (fresh passkey assertion)
POST /admin/api/auth/app/redeem public:one-use app sign-in code (new session)";

/// Anansi rows, same shape and reasons as [`gate::ANANSI`].
pub const ANANSI: &str = r#"
[routes."/admin/api/auth/app/start"]
kind = "auth"
max_bytes = 4096
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
[routes."/admin/api/auth/app/approve"]
kind = "auth"
max_bytes = 65536
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
[routes."/admin/api/auth/app/redeem"]
kind = "auth"
max_bytes = 4096
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
"#;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/auth/app/start", post(start))
        .route("/admin/api/auth/app/approve", post(approve))
        .route("/admin/api/auth/app/redeem", post(redeem))
        .route_layer(from_fn_with_state(gate::rate(), gate::limit))
}

fn service(st: &AppState) -> AppHandoff {
    AppHandoff::new(Policy::default(), Arc::new(SystemClock), st.devices.clone())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    challenge: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approve {
    request: String,
    challenge: String,
    credential: PublicKeyCredential,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Redeem {
    code: String,
    verifier: String,
}

async fn start(
    State(st): State<AppState>,
    ci: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(b): Json<Start>,
) -> Response {
    let ip = gate::issuer_ip(ci.as_ref().map(|e| &e.0));
    match service(&st).start(&st.store, &b.challenge, &ip) {
        Ok(s) => reply(
            StatusCode::OK,
            json!({ "page": format!("/admin/app-sign-in#{}", s.request), "expires_ms": s.expires_ms }),
        ),
        Err(Error::BadChallenge) => err(StatusCode::BAD_REQUEST, "bad_challenge"),
        Err(Error::Limited) => gate::too_many("rate_limited", 60),
        Err(e) => internal(e),
    }
}

async fn approve(State(st): State<AppState>, h: HeaderMap, Json(b): Json<Approve>) -> Response {
    let f = Finish {
        challenge: b.challenge,
        credential: b.credential,
    };
    let who = match assertion(&st, &h, &f) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    match service(&st).approve(&st.store, &ChainHook, &b.request, who) {
        Ok(link) => reply(StatusCode::OK, json!({ "redirect": link })),
        Err(Error::Invalid) => err(StatusCode::GONE, "bad_request_token"),
        Err(e) => internal(e),
    }
}

async fn redeem(State(st): State<AppState>, h: HeaderMap, Json(b): Json<Redeem>) -> Response {
    let prev = token(&h);
    match service(&st).redeem(&st.store, &ChainHook, &b.code, &b.verifier, prev.as_deref()) {
        Ok(i) => issued(&i),
        Err(Error::Invalid) => err(StatusCode::UNAUTHORIZED, "bad_code"),
        Err(e) => internal(e),
    }
}
