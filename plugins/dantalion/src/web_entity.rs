//! Entity routes: `GET /e/{name}?period=&community=` (buckets, label mix, quotes),
//! `GET /e/{name}/items?community=&from=&to=&label=` (the rows behind a number),
//! `GET /e/{name}/report.csv|report.html`; writes behind `dantalion.label` + CSRF:
//! `POST /entities {name, terms}`, `POST /labels {item, entity, label}`,
//! `POST /e/{name}/pass` (the free lexicon labeller under the settings budget).

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::aggregate::{aggregate, labelled, Period};
use crate::label::Label;
use crate::web::{error, failed, js, wants_html, St, VIEW};
use crate::{html, Entities, Entity};

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/e/{name}", get(page))
        .route("/e/{name}/items", get(items))
        .with_state(st)
}

#[derive(Deserialize, Default)]
pub(crate) struct Q {
    pub period: Option<String>,
    pub community: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub label: Option<String>,
}

pub(crate) type Out<T> = Result<T, Box<Response>>;

/// Gate on VIEW and load the entity (404 if unknown).
pub(crate) fn load(s: &St, h: &HeaderMap, name: &str) -> Out<(Entities, Entity)> {
    s.gate(h, VIEW)?;
    let es = Entities(s.archive.clone());
    match es.get(name) {
        Ok(Some(e)) => Ok((es, e)),
        Ok(None) => Err(Box::new(error(
            StatusCode::NOT_FOUND,
            "dantalion.no_entity",
        ))),
        Err(e) => Err(Box::new(failed(&e))),
    }
}

/// One request's period, buckets and labelled items.
pub(crate) type Built = (
    Period,
    Vec<crate::aggregate::Bucket>,
    Vec<(crate::ItemRow, Label, bool)>,
);

/// Buckets and labelled items for one request.
pub(crate) fn build(s: &St, es: &Entities, e: &Entity, q: &Q) -> crate::Result<Built> {
    let period = q
        .period
        .as_deref()
        .and_then(Period::parse)
        .unwrap_or(Period::All);
    let c = q.community.as_deref().filter(|c| !c.is_empty());
    let b = aggregate(es, e, c, period, s.settings().shrink)?;
    Ok((period, b, labelled(es, e, c)?))
}

async fn page(
    State(s): State<St>,
    h: HeaderMap,
    Path(n): Path<String>,
    Query(q): Query<Q>,
) -> Response {
    let (es, e) = match load(&s, &h, &n) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match build(&s, &es, &e, &q) {
        Ok((p, b, i)) if wants_html(&h) => html::entity(&e, p, &b, &i),
        Ok((p, b, i)) => {
            let mix: Vec<_> = Label::ALL
                .iter()
                .map(|l| (l.as_str(), i.iter().filter(|x| x.1 == *l).count()))
                .collect();
            let quotes: Vec<_> = i
                .iter()
                .take(20)
                .map(|(r, l, hu)| json!({"item": r, "label": l, "human": hu}))
                .collect();
            js(
                StatusCode::OK,
                &json!({"entity": e, "period": p, "buckets": b, "mix": mix, "quotes": quotes}),
            )
        }
        Err(x) => failed(&x),
    }
}

async fn items(
    State(s): State<St>,
    h: HeaderMap,
    Path(n): Path<String>,
    Query(q): Query<Q>,
) -> Response {
    let (es, e) = match load(&s, &h, &n) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let c = q.community.as_deref().filter(|c| !c.is_empty());
    let (from, to) = (
        q.from.unwrap_or(0),
        q.to.filter(|t| *t > 0).unwrap_or(i64::MAX),
    );
    let want = q.label.as_deref().and_then(Label::parse);
    match labelled(&es, &e, c) {
        Ok(v) => {
            let rows: Vec<_> = v
                .into_iter()
                .filter(|(i, l, _)| {
                    i.created_at >= from && i.created_at < to && want.is_none_or(|w| w == *l)
                })
                .map(|(i, l, hu)| json!({"item": i, "label": l, "human": hu}))
                .collect();
            js(
                StatusCode::OK,
                &json!({"entity": e.name, "count": rows.len(), "rows": rows}),
            )
        }
        Err(x) => failed(&x),
    }
}
