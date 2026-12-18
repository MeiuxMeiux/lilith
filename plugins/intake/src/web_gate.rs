//! Gates shared by the routes. Public: the host's kernel bucket (429 + `Retry-After`);
//! writes must be `application/json` (a cross-site form cannot send that without a
//! preflight), a signed-in caller must send CSRF, and the bot check's signed form token
//! is the stranger's CSRF. Admin: a live session (401), then `intake.manage` read live
//! and, on writes, CSRF (403). Bodies are capped and decoded strictly.

use axum::body::{to_bytes, Body};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::web::{error, St};
use crate::web_host::{Caller, MANAGE_PERM};

/// A refusal is the response to send (boxed: responses are large).
pub(crate) type Out<T> = Result<T, Box<Response>>;

pub(crate) fn boxed(r: Response) -> Box<Response> {
    Box::new(r)
}

/// Throttle only (public reads).
pub(crate) fn throttle(s: &St, req: &Request) -> Out<()> {
    let Err(ms) = s.host.throttle(req) else {
        return Ok(());
    };
    let mut res = error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    let secs = ms.div_ceil(1000).max(1).to_string();
    if let Ok(v) = HeaderValue::from_str(&secs) {
        res.headers_mut().insert(header::RETRY_AFTER, v);
    }
    Err(boxed(res))
}

/// Throttle, content type, member CSRF; then the capped body as string fields (what
/// the bot check reads) plus the parts. Non-string values are a 400.
pub(crate) async fn public_write(s: &St, req: Request, max: usize) -> Out<(Parts, Fields)> {
    public_in(s, req, max, false).await.map(|(p, f, _)| (p, f))
}

/// As [`public_write`]; with `form` a no-JS `application/x-www-form-urlencoded` post is
/// taken too (its signed bot token is its CSRF; a signed-in caller still needs the
/// header, so a cross-site post into a session is refused). `.2` = it came as a form.
pub(crate) async fn public_in(
    s: &St,
    req: Request,
    max: usize,
    form: bool,
) -> Out<(Parts, Fields, bool)> {
    throttle(s, &req)?;
    let ct = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    let is_form = form && ct.is_some_and(|c| c.starts_with("application/x-www-form-urlencoded"));
    if !is_form && !ct.is_some_and(|c| c.starts_with("application/json")) {
        return Err(boxed(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response()));
    }
    if s.host.who(req.headers()).is_some_and(|w| !w.csrf_ok) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    let (parts, body) = req.into_parts();
    let bytes = read(body, max).await?;
    if is_form {
        let f = crate::request::form::decode(&bytes)
            .ok_or_else(|| boxed(error(StatusCode::BAD_REQUEST, "intake.bad_body")))?;
        return Ok((parts, Fields(f), true));
    }
    let bad = || boxed(error(StatusCode::BAD_REQUEST, "intake.bad_body"));
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&bytes) else {
        return Err(bad());
    };
    let mut fields = Vec::with_capacity(map.len());
    for (k, v) in map {
        match v {
            Value::String(v) => fields.push((k, v)),
            Value::Number(n) => fields.push((k, n.to_string())),
            _ => return Err(bad()),
        }
    }
    Ok((parts, Fields(fields), false))
}

/// Posted fields in order (string or number values only).
#[derive(Debug)]
pub(crate) struct Fields(pub Vec<(String, String)>);

impl Fields {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
}

async fn read(body: Body, max: usize) -> Out<axum::body::Bytes> {
    to_bytes(body, max)
        .await
        .map_err(|_| boxed(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")))
}

/// Admin read: session (401), `intake.manage` live (403).
pub(crate) fn admin(s: &St, req: &Request, write: bool) -> Out<Caller> {
    let who = s
        .host
        .who(req.headers())
        .ok_or_else(|| boxed(StatusCode::UNAUTHORIZED.into_response()))?;
    if (write && !who.csrf_ok) || !s.host.can(&who.id, MANAGE_PERM) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    Ok(who)
}

/// Admin write: the gate, then a capped strict JSON body.
pub(crate) async fn admin_body<T: DeserializeOwned>(
    s: &St,
    req: Request,
    max: usize,
) -> Out<(Caller, T)> {
    let who = admin(s, &req, true)?;
    let bytes = read(req.into_body(), max).await?;
    let v = serde_json::from_slice(&bytes)
        .map_err(|_| boxed(error(StatusCode::BAD_REQUEST, "intake.bad_body")))?;
    Ok((who, v))
}
