//! Moderation HTTP API (W4-04d), under `/p/community` behind the host [`Gate`]:
//! no session 401; writes need CSRF (403); `can_moderate` read live per request (403).
//! - `GET /mod/queue`: held or flagged comments. `GET|PUT /mod/rules`: hold rules (PUT
//!   also needs [`RULES_PERM`]). `POST /mod/comments/{id}/approve|hide {reason}`.
//! - `POST /mod/members/{id}/ban|shadow {reason, until?}`, `unban|unshadow {reason}`.
//! - `POST /c/{subject}/flag {comment, reason, note}`: any signed-in member (rate-limited).
//!
//! Actions answer 204; a rejected reason or body field is 422. Every response is no-store.
//! The library audits every action and never deletes (hide keeps the row).

mod act;

use std::sync::Arc;

use axum::body::Bytes;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::comments::{Comments, Error};
use crate::gate::Gate;
use act::{comment, flag, member, queue, rules_get, rules_put};

/// Permission for `PUT /mod/rules` (admin by default; registered by the manifest).
pub const RULES_PERM: &str = "community.rules";

#[derive(Clone)]
struct St {
    c: Comments,
    gate: Arc<dyn Gate>,
}

fn js(code: StatusCode, v: &serde_json::Value) -> Response {
    let h = [(header::CONTENT_TYPE, "application/json")];
    (code, h, v.to_string()).into_response()
}

async fn no_store(mut r: Response) -> Response {
    let v = header::HeaderValue::from_static("no-store");
    r.headers_mut().insert(header::CACHE_CONTROL, v);
    r
}

fn fail(e: &Error) -> Response {
    let code = match e {
        Error::Bad(_) => StatusCode::UNPROCESSABLE_ENTITY,
        Error::NotMember => StatusCode::FORBIDDEN,
        e => e.status(),
    };
    js(code, &json!({ "error": e.to_string() }))
}

fn done(r: Result<(), Error>) -> Response {
    r.map_or_else(|e| fail(&e), |()| StatusCode::NO_CONTENT.into_response())
}

/// Session (401), CSRF on writes (403), then live moderator (403). The actor's id.
fn actor(s: &St, head: &HeaderMap, write: bool, moderate: bool) -> Result<String, Box<Response>> {
    let who = s
        .gate
        .who(head)
        .ok_or_else(|| Box::new(StatusCode::UNAUTHORIZED.into_response()))?;
    if (write && !who.csrf_ok) || (moderate && !s.c.can_moderate(&who.id)) {
        return Err(Box::new(StatusCode::FORBIDDEN.into_response()));
    }
    Ok(who.id)
}

fn body<T: for<'a> Deserialize<'a>>(b: &Bytes) -> Result<T, Box<Response>> {
    serde_json::from_slice(b).map_err(|_| Box::new(fail(&Error::Bad("malformed body"))))
}

/// The moderation routes over `c` with the host's `gate`.
pub fn router(c: Comments, gate: Arc<dyn Gate>) -> Router {
    Router::new()
        .route("/mod/queue", get(queue))
        .route("/mod/rules", get(rules_get).put(rules_put))
        .route("/mod/comments/{id}/{action}", post(comment))
        .route("/mod/members/{id}/{action}", post(member))
        .route("/c/{subject}/flag", post(flag))
        .layer(axum::middleware::map_response(no_store))
        .with_state(St { c, gate })
}
