//! Entity dumps and writes: `GET /e/{name}/report.csv|report.html` (`dantalion.view`);
//! behind `dantalion.label` + CSRF: `POST /entities {name, terms}`,
//! `POST /labels {item, entity, label}`, `POST /e/{name}/pass` (the free lexicon
//! labeller under the settings budget; cached rows cost nothing).

use axum::body::to_bytes;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::label::{self, Label, Lexicon};
use crate::report::{self, Report};
use crate::web::{error, failed, js, typed, St, LABEL};
use crate::web_entity::{build, load, Out, Q};
use crate::Entities;

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/e/{name}/report.csv", get(csv))
        .route("/e/{name}/report.html", get(dump))
        .route("/e/{name}/pass", post(pass))
        .route("/entities", post(put_entity))
        .route("/labels", post(put_label))
        .with_state(st)
}

async fn csv(
    State(s): State<St>,
    h: HeaderMap,
    Path(n): Path<String>,
    Query(q): Query<Q>,
) -> Response {
    dumped(&s, &h, &n, &q, false)
}

async fn dump(
    State(s): State<St>,
    h: HeaderMap,
    Path(n): Path<String>,
    Query(q): Query<Q>,
) -> Response {
    dumped(&s, &h, &n, &q, true)
}

fn dumped(s: &St, h: &HeaderMap, n: &str, q: &Q, as_html: bool) -> Response {
    let (es, e) = match load(s, h, n) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let (period, buckets, items) = match build(s, &es, &e, q) {
        Ok(v) => v,
        Err(x) => return failed(&x),
    };
    let community = q.community.as_deref().filter(|c| !c.is_empty());
    let r = Report {
        entity: &e,
        community,
        period,
        buckets: &buckets,
        items: &items,
    };
    if as_html {
        typed(StatusCode::OK, report::html(&r), "text/html; charset=utf-8")
    } else {
        typed(StatusCode::OK, report::csv(&r), "text/csv; charset=utf-8")
    }
}

/// Gate a write (LABEL + CSRF) and decode its small JSON body.
async fn body<T: for<'d> Deserialize<'d>>(s: &St, req: Request) -> Out<(String, T)> {
    let who = s.gate(req.headers(), LABEL)?;
    let b = to_bytes(req.into_body(), 8 * 1024)
        .await
        .map_err(|_| Box::new(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")))?;
    let v = serde_json::from_slice(&b)
        .map_err(|_| Box::new(error(StatusCode::BAD_REQUEST, "dantalion.bad_body")))?;
    Ok((who.id, v))
}

async fn pass(State(s): State<St>, Path(n): Path<String>, req: Request) -> Response {
    if let Err(r) = s.gate(req.headers(), LABEL) {
        return *r;
    }
    let (es, e) = match load(&s, req.headers(), &n) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let run = es.items(&e, None).and_then(|i| {
        label::pass(
            &s.archive,
            &e.name,
            &i,
            &Lexicon,
            s.settings().label_budget_micros,
        )
    });
    match run {
        Ok(p) => js(StatusCode::OK, &json!(p)),
        Err(x) => failed(&x),
    }
}

#[derive(Deserialize)]
struct NewEntity {
    name: String,
    terms: String,
}

async fn put_entity(State(s): State<St>, req: Request) -> Response {
    let (_, b): (_, NewEntity) = match body(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match Entities(s.archive.clone()).put(&b.name, &b.terms) {
        Ok(e) => js(StatusCode::OK, &json!(e)),
        Err(x) => failed(&x),
    }
}

#[derive(Deserialize)]
struct NewLabel {
    item: String,
    entity: String,
    label: String,
}

async fn put_label(State(s): State<St>, req: Request) -> Response {
    let (who, b): (_, NewLabel) = match body(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Some(l) = Label::parse(&b.label) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "dantalion.bad_label");
    };
    match Entities(s.archive.clone()).get(&b.entity) {
        Ok(Some(_)) => {}
        Ok(None) => return error(StatusCode::NOT_FOUND, "dantalion.no_entity"),
        Err(x) => return failed(&x),
    }
    match label::human(&s.archive, &b.item, &b.entity, &who, l) {
        Ok(()) => js(StatusCode::OK, &json!({"ok": true})),
        Err(x) => failed(&x),
    }
}
