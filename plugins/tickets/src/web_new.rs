//! `POST /p/tickets/new`: throttle -> body cap -> multipart -> caller or bot check (a
//! failure goes to the host's [`super::Hold`]: held files nothing) -> kind, shot
//! count/size -> decode gate permit (503 `busy`) -> on `spawn_blocking`: decode + encode
//! each shot once -> quota, ticket and shots in one write. Every refusal stores nothing.

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use lilith_store::Ulid;

use super::gate::BUSY_RETRY_SECS;
use super::intake;
use super::objects::file;
use super::page::Refill;
use super::{fail, json, refuse, TicketsWeb};
use crate::check::{ATTACH_MAX_BYTES, ATTACH_MAX_COUNT};
use crate::{Kind, NewTicket, Reporter};

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

/// The JSON answer, or for a no-JS form post its HTML one ([`super::page`]).
pub(super) async fn create(State(w): State<TicketsWeb>, req: Request) -> Response {
    let html = super::page::html_post(req.headers())
        .then(|| (req.headers().clone(), req.extensions().clone()));
    let mut keep = Refill::default();
    let res = run(&w, req, &mut keep).await;
    match html {
        Some(ctx) => super::page::answer(&w, &ctx, res, keep).await,
        None => res,
    }
}

async fn run(w: &TicketsWeb, req: Request, keep: &mut Refill) -> Response {
    if let Err(secs) = w.host.throttle(&req) {
        return retry(StatusCode::TOO_MANY_REQUESTS, "slow_down", secs);
    }
    let Some(claim) = intake::claim(req.headers()) else {
        return fail(StatusCode::PAYLOAD_TOO_LARGE, "too_large", None);
    };
    let Some(_room) = w.intake.take(claim) else {
        return retry(StatusCode::SERVICE_UNAVAILABLE, "busy", BUSY_RETRY_SECS);
    };
    let (head, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, claim).await else {
        return fail(StatusCode::PAYLOAD_TOO_LARGE, "too_large", None);
    };
    let ct = head.headers.get(header::CONTENT_TYPE);
    let ct = ct.and_then(|v| v.to_str().ok()).unwrap_or("");
    let Some(parts) = w.host.parts(ct, &bytes) else {
        return fail(StatusCode::BAD_REQUEST, "bad_form", None);
    };
    let (mut text, mut shots) = (Vec::new(), Vec::new());
    for (name, data) in parts {
        if name == "shot" {
            // An empty file input still sends a part; it is not a shot.
            if !data.is_empty() {
                shots.push(data);
            }
        } else {
            let (cap, field) = intake::text_cap(&name);
            if data.len() > cap {
                return fail(BAD, "too_long", Some(field));
            }
            let Ok(s) = std::str::from_utf8(&data).map(str::to_owned) else {
                return fail(BAD, "bad_text", Some("form"));
            };
            text.push((name, s));
        }
    }
    keep.take(&text);
    // No-JS signed-in submits carry the token as a `csrf` field; never judged or stored.
    let field = text
        .iter()
        .position(|(n, _)| n == "csrf")
        .map(|i| text.remove(i).1);
    let csrf_field = || match (field.as_deref(), w.host.csrf(&head.headers)) {
        (Some(f), Some(t)) => ct_eq(f.as_bytes(), t.as_bytes()),
        _ => false,
    };
    let reporter = match w.host.who(&head.headers) {
        Some(c) if c.csrf_ok || csrf_field() => Reporter::User(c.id),
        Some(_) => return fail(StatusCode::FORBIDDEN, "csrf", None),
        None if w.host.bot(&head, &text) => Reporter::anonymous(&Ulid::new().to_string()),
        None => return w.host.hold(&head, &text).answer(),
    };
    let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let Some(kind) = get("kind").and_then(Kind::parse) else {
        return fail(BAD, "bad_kind", Some("kind"));
    };
    if shots.len() > ATTACH_MAX_COUNT {
        return fail(BAD, "too_many_shots", Some("shot"));
    }
    if shots.iter().any(|s| s.len() > ATTACH_MAX_BYTES) {
        return fail(StatusCode::PAYLOAD_TOO_LARGE, "too_large", Some("shot"));
    }
    let pin = match crate::Anchor::from_fields(get) {
        Ok(p) => p,
        Err(e) => return refuse(&e),
    };
    let new = NewTicket {
        title: get("title").unwrap_or("").to_owned(),
        body: get("body").unwrap_or("").to_owned(),
        kind,
        page_url: get("page_url").filter(|u| !u.is_empty()).map(str::to_owned),
        user_agent: intake::user_agent(&head.headers),
        reporter,
    };
    let filed = if shots.is_empty() {
        file(w, &new, &shots)
    } else {
        let Some(permit) = w.gate.enter().await else {
            return retry(StatusCode::SERVICE_UNAVAILABLE, "busy", BUSY_RETRY_SECS);
        };
        let w = w.clone();
        let job = tokio::task::spawn_blocking(move || {
            let _held = permit;
            file(&w, &new, &shots)
        });
        match job.await {
            Ok(r) => r,
            Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "store", None),
        }
    };
    match filed {
        Ok(t) => {
            // Checked above; a store hiccup here leaves the report filed, just unpinned.
            pin.map(|a| w.book.pin(&t.id, &a, "reporter").ok());
            json(
                StatusCode::CREATED,
                serde_json::json!({ "number": t.number }),
            )
        }
        Err(e) => refuse(&e),
    }
}

/// `{error}` with a `Retry-After` of `secs` (at least 1).
fn retry(code: StatusCode, what: &str, secs: u64) -> Response {
    let mut r = fail(code, what, None);
    if let Ok(v) = HeaderValue::from_str(&secs.max(1).to_string()) {
        r.headers_mut().insert(header::RETRY_AFTER, v);
    }
    r
}

/// Constant-time equality (length leaks only, as for any token compare).
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
