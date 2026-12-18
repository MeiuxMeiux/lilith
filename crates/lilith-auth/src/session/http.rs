//! axum glue: [`layer`] resolves the cookie once per request; extractors refuse.
//!
//! - [`layer`] (use with `axum::middleware::from_fn_with_state`) reads the
//!   `__Host-` cookie, resolves it and puts the [`Session`] in request extensions. A
//!   rotation sets the new cookie on the response; a dead token clears the cookie.
//!   A handler that sets the session cookie itself (sign-in, step-up) wins.
//! - [`RequireSession`]: 401 without a live session.
//! - [`RequireStepUp`]: 401 with a step-up hint unless stepped up within 5 minutes.
//! - [`CsrfGuard`]: on unsafe methods, 403 unless `x-csrf-token` matches (constant time).
//!
//! Store calls are short and synchronous (SQLite); permission checks stay with
//! `rbac::authorize` in the handler, live, on every request.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::{header, request::Parts, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use lilith_store::Store;

use super::{clear_cookie, ct_eq, from_cookie_header, Error, Session, Sessions};
use super::{COOKIE, CSRF_HEADER, STEP_UP_MS};

/// State for [`layer`].
#[derive(Debug, Clone)]
pub struct SessionState {
    pub store: Store,
    pub sessions: Sessions,
}

/// Why an extractor refused. 401 for sign-in or step-up, 403 for CSRF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    SignIn,
    StepUp,
    Csrf,
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (code, body) = match self {
            Refusal::SignIn => (StatusCode::UNAUTHORIZED, r#"{"error":"sign_in_required"}"#),
            Refusal::StepUp => (StatusCode::UNAUTHORIZED, r#"{"error":"step_up_required"}"#),
            Refusal::Csrf => (StatusCode::FORBIDDEN, r#"{"error":"csrf"}"#),
        };
        let mut res = (code, [(header::CONTENT_TYPE, "application/json")], body).into_response();
        if self == Refusal::StepUp {
            let hint = format!("StepUp max_age={}", STEP_UP_MS / 1000);
            if let Ok(v) = HeaderValue::from_str(&hint) {
                res.headers_mut().insert(header::WWW_AUTHENTICATE, v);
            }
        }
        res
    }
}

fn presented(parts: &axum::http::HeaderMap) -> Option<String> {
    let mut vals = parts.get_all(header::COOKIE).iter();
    vals.find_map(|v| {
        v.to_str()
            .ok()
            .and_then(from_cookie_header)
            .map(str::to_owned)
    })
}

/// Resolve the session cookie for every request behind it.
pub async fn layer(State(st): State<SessionState>, mut req: Request, next: Next) -> Response {
    let mut cookie = None;
    if let Some(token) = presented(req.headers()) {
        match st.sessions.resolve(&st.store, &token) {
            Ok(s) => {
                cookie = s.rotated.as_ref().map(|i| i.cookie.clone());
                req.extensions_mut().insert(s);
            }
            Err(Error::Store(_) | Error::Rbac(_) | Error::Random(_)) => {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            Err(_) => cookie = Some(clear_cookie()),
        }
    }
    let mut res = next.run(req).await;
    let prefix = format!("{COOKIE}=");
    let handler_set = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|v| v.to_str().is_ok_and(|v| v.starts_with(&prefix)));
    if let (Some(c), false) = (cookie, handler_set) {
        if let Ok(v) = HeaderValue::from_str(&c) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    res
}

fn session(parts: &Parts) -> Option<Session> {
    parts.extensions.get::<Session>().cloned()
}

/// A live session, or 401.
#[derive(Debug, Clone)]
pub struct RequireSession(pub Session);

impl<S: Send + Sync> FromRequestParts<S> for RequireSession {
    type Rejection = Refusal;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Refusal> {
        session(parts).map(Self).ok_or(Refusal::SignIn)
    }
}

/// A live session stepped up within the last 5 minutes, or 401 with a step-up hint.
#[derive(Debug, Clone)]
pub struct RequireStepUp(pub Session);

impl<S: Send + Sync> FromRequestParts<S> for RequireStepUp {
    type Rejection = Refusal;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Refusal> {
        let s = session(parts).ok_or(Refusal::SignIn)?;
        if s.stepped_up() {
            Ok(Self(s))
        } else {
            Err(Refusal::StepUp)
        }
    }
}

/// CSRF check: safe methods pass; others need a session and a matching header.
#[derive(Debug, Clone, Copy)]
pub struct CsrfGuard;

impl<S: Send + Sync> FromRequestParts<S> for CsrfGuard {
    type Rejection = Refusal;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Refusal> {
        if matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
            return Ok(Self);
        }
        let s = session(parts).ok_or(Refusal::Csrf)?;
        let sent = parts.headers.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        match sent {
            Some(t) if ct_eq(t, &s.presented_csrf) => Ok(Self),
            _ => Err(Refusal::Csrf),
        }
    }
}
