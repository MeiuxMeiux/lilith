//! Auth routes under /admin/api/auth (A2-02/04): passkey sign-in, sign-out, step-up. Step-up
//! (stepup.js): begin -> {challenge, options}; finish -> rotated cookie + `x-csrf-token`.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Json, Router};
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_auth::session::{from_cookie_header, Issued, CSRF_HEADER};
use lilith_auth::webauthn::{Error as WaError, PublicKeyCredential};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

pub mod gate;
use gate::{issuer_ip, too_many};

use crate::state::{err, internal, AppState};

/// Routes: sign-in begin/finish and step-up begin/finish (behind the SEC-A7 [`gate`]),
/// sign-out.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/auth/sign-in/begin", post(begin))
        .route("/admin/api/auth/sign-in/finish", post(sign_in))
        .route("/admin/api/auth/step-up/begin", post(step_begin))
        .route("/admin/api/auth/step-up/finish", post(step_finish))
        .route_layer(from_fn_with_state(gate::rate(), gate::limit))
        .route("/admin/api/auth/sign-out", post(sign_out))
}

/// The assertion the browser posts back.
#[derive(Debug, Deserialize)]
pub struct Finish {
    pub challenge: String,
    pub credential: PublicKeyCredential,
}

/// The raw session token from the `__Host-` cookie, if one was sent.
pub fn token(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|v| from_cookie_header(v).map(str::to_owned))
}

/// A response carrying a freshly issued session: cookie + CSRF header + body.
pub fn issued(i: &Issued) -> Response {
    let mut res = crate::state::json(StatusCode::OK, json!({ "ok": true, "csrf": i.csrf }));
    if let Ok(v) = HeaderValue::from_str(&i.cookie) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&i.csrf) {
        res.headers_mut().insert(CSRF_HEADER, v);
    }
    res
}

/// Start a passkey assertion for `issuer` (sign-in and step-up share the ceremony);
/// an issuer holding too many live challenges gets 429 `too_many_challenges`.
fn start(st: &AppState, issuer: &str) -> Response {
    match st.passkeys.start_sign_in_for(&st.store, issuer) {
        Ok((id, rcr)) => crate::state::json(
            StatusCode::OK,
            json!({ "challenge": id.to_string(), "options": rcr }),
        ),
        Err(WaError::TooManyChallenges) => too_many("too_many_challenges", 60),
        Err(e) => internal(e),
    }
}

async fn begin(
    State(st): State<AppState>,
    ci: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Response {
    start(&st, &issuer_ip(ci.as_ref().map(|e| &e.0)))
}

fn assertion(st: &AppState, f: &Finish) -> Result<lilith_auth::webauthn::SignIn, Box<Response>> {
    let id: Ulid = f
        .challenge
        .parse()
        .map_err(|_| Box::new(err(StatusCode::BAD_REQUEST, "bad_challenge")))?;
    st.passkeys
        .finish_sign_in(&st.store, id, &f.credential)
        .map_err(|_| Box::new(err(StatusCode::UNAUTHORIZED, "passkey_refused")))
}

async fn sign_in(State(st): State<AppState>, h: HeaderMap, Json(f): Json<Finish>) -> Response {
    let who = match assertion(&st, &f) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    let prev = token(&h);
    match st.devices.sign_in(&st.store, who, "admin", prev.as_deref()) {
        Ok(i) => issued(&i),
        Err(e) => internal(e),
    }
}

async fn sign_out(
    State(st): State<AppState>,
    _s: RequireSession,
    _c: CsrfGuard,
    h: HeaderMap,
) -> Response {
    if let Some(t) = token(&h) {
        if let Err(e) = st.sessions.sign_out(&st.store, &t) {
            return internal(e);
        }
    }
    let mut res = crate::state::json(StatusCode::OK, json!({ "ok": true }));
    if let Ok(v) = HeaderValue::from_str(&lilith_auth::session::clear_cookie()) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
    res
}

async fn step_begin(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    start(&st, &format!("user:{}", s.user))
}

async fn step_finish(
    State(st): State<AppState>,
    _s: RequireSession,
    _c: CsrfGuard,
    h: HeaderMap,
    Json(f): Json<Finish>,
) -> Response {
    let who = match assertion(&st, &f) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    let Some(t) = token(&h) else {
        return err(StatusCode::UNAUTHORIZED, "sign_in_required");
    };
    match st.sessions.step_up(&st.store, &t, who) {
        Ok(i) => issued(&i),
        Err(lilith_auth::session::Error::WrongUser) => err(StatusCode::FORBIDDEN, "wrong_user"),
        Err(e) => internal(e),
    }
}
