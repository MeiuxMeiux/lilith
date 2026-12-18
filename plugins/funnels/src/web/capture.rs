//! The capture POST (`POST /{slug}/{pos}`): bot check, then the lead store, then the
//! mail list's double opt-in. A bot, a duplicate and a new lead all get the same
//! redirect to the next step; a bad address gets the form again.

use std::net::SocketAddr;

use axum::body::to_bytes;
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use super::page::{self, consent, View};
use super::public::{href, locate, missing, oops};
use super::Web;
use crate::error::Error;
use crate::model::{Step, StepKind, Variant};
use crate::stats::Event;

const MAX_BODY: usize = 8192;

fn field<'a>(f: &'a [(String, String)], k: &str) -> &'a str {
    f.iter()
        .find(|(n, _)| n == k)
        .map_or("", |(_, v)| v.as_str())
}

fn onward(to: String) -> Response {
    (
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, to),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
    )
        .into_response()
}

pub async fn capture(
    State(w): State<Web>,
    Path((slug, pos)): Path<(String, i64)>,
    req: Request,
) -> Response {
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let head = req.headers().clone();
    let Ok(bytes) = to_bytes(req.into_body(), MAX_BODY).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let form: Vec<(String, String)> = serde_urlencoded::from_bytes(&bytes).unwrap_or_default();
    let Ok(found) = locate(&w, &slug, pos) else {
        return oops();
    };
    let Some((title, steps, i)) = found else {
        return missing();
    };
    let step = &steps[i];
    if step.kind != StepKind::Capture {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let next = steps
        .get(i + 1)
        .map_or_else(|| format!("/p/funnels/{slug}"), |s| href(&slug, s));
    if !w.bot.human(ip, &form) {
        return onward(next);
    }
    let Ok(vars) = w.book.variants(&step.id) else {
        return oops();
    };
    let shown = field(&form, "variant");
    let Some(v) = vars
        .iter()
        .find(|v| v.id == shown && v.state == crate::VariantState::Live)
    else {
        return missing();
    };
    let Ok(copy) = w.book.copy(&v.id) else {
        return oops();
    };
    let words = consent(&copy).to_owned();
    let Ok(Some((funnel, _))) = w.book.funnel(&slug) else {
        return oops();
    };
    let email = field(&form, "email");
    match w.book.add_lead(&funnel, Some(&v.id), email, &words) {
        Ok(_) => {
            let by = (!super::opted_out(&head)).then_some(v.id.as_str());
            let _ = w.book.count(&step.id, by, Event::Lead);
            // The opt-in mail is the host's; with no mail key it stays queued.
            let _ = w.mail.subscribe(&slug, email.trim(), &words);
            onward(next)
        }
        Err(Error::Duplicate) => onward(next),
        Err(Error::Invalid(_)) => again(&w, (&title, &slug, step), v, &copy),
        Err(_) => oops(),
    }
}

/// The capture page again, 400, with a note and a fresh bot token.
fn again(
    w: &Web,
    (title, slug, step): (&str, &str, &Step),
    v: &Variant,
    copy: &crate::copy::Copy,
) -> Response {
    let mut hidden = w.bot.fields();
    hidden.push(("variant".into(), v.id.clone()));
    let view = View {
        title,
        kind: step.kind,
        copy,
        here: href(slug, step),
        next: None,
        hidden,
        note: Some("Check the email address and try again."),
    };
    page::page(StatusCode::BAD_REQUEST, &view, None)
}
