//! Public step pages (`GET /{slug}`, `GET /{slug}/{pos}`), served without script; the
//! capture POST on the same path is [`super::capture`].

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use super::page::{self, View};
use super::{who, Web};
use crate::error::Error;
use crate::model::{Step, StepKind};
use crate::stats::Event;

pub fn router(w: Web) -> Router {
    Router::new()
        .route("/{slug}", get(|s, p: Path<String>, h| show(s, p.0, 0, h)))
        .route(
            "/{slug}/{pos}",
            get(|s, p: Path<(String, i64)>, h| show(s, p.0 .0, p.0 .1, h))
                .post(super::capture::capture),
        )
        .with_state(w)
}

pub(super) fn missing() -> Response {
    (
        StatusCode::NOT_FOUND,
        [(header::CACHE_CONTROL, "no-store")],
        "not found",
    )
        .into_response()
}

pub(super) fn oops() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "funnel unavailable").into_response()
}

/// Funnel title, its steps and the index of the one at `pos`.
pub(super) fn locate(
    w: &Web,
    slug: &str,
    pos: i64,
) -> Result<Option<(String, Vec<Step>, usize)>, Error> {
    let Some((id, title)) = w.book.funnel(slug)? else {
        return Ok(None);
    };
    let steps = w.book.steps(&id)?;
    let at = steps.iter().position(|s| s.pos == pos);
    Ok(at.map(|i| (title, steps, i)))
}

pub(super) fn href(slug: &str, s: &Step) -> String {
    format!("/p/funnels/{slug}/{}", s.pos)
}

async fn show(State(w): State<Web>, slug: String, pos: i64, head: HeaderMap) -> Response {
    let Ok(found) = locate(&w, &slug, pos) else {
        return oops();
    };
    let Some((title, steps, i)) = found else {
        return missing();
    };
    let Ok((id, cookie, named)) = who(&head) else {
        return oops();
    };
    let step = &steps[i];
    let Ok(Some(v)) = w.book.assign(&step.id, &id) else {
        return missing();
    };
    let Ok(copy) = w.book.copy(&v.id) else {
        return oops();
    };
    let counted = named.then_some(v.id.as_str());
    if w.book.count(&step.id, counted, Event::View).is_err() {
        return oops();
    }
    let mut hidden = Vec::new();
    if step.kind == StepKind::Capture {
        hidden = w.bot.fields();
        hidden.push(("variant".into(), v.id.clone()));
    }
    let view = View {
        title: &title,
        kind: step.kind,
        copy: &copy,
        here: href(&slug, step),
        next: steps.get(i + 1).map(|s| href(&slug, s)),
        hidden,
        note: None,
    };
    page::page(StatusCode::OK, &view, cookie)
}
