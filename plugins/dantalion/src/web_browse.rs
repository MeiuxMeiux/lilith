//! Browse and search routes: `GET /` (communities), `GET /c/{community}?before=`,
//! `GET /t/{id}`, `GET /search?q=&community=`. All need `dantalion.view`.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_search::Expr;
use serde::Deserialize;
use serde_json::json;

use crate::html;
use crate::web::{error, failed, js, wants_html, St, VIEW};

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/c/{community}", get(community))
        .route("/t/{id}", get(thread))
        .route("/search", get(search))
        .with_state(st)
}

macro_rules! gate {
    ($s:expr, $h:expr) => {
        if let Err(r) = $s.gate(&$h, VIEW) {
            return *r;
        }
    };
}

async fn home(State(s): State<St>, h: HeaderMap) -> Response {
    gate!(s, h);
    let es = crate::Entities(s.archive.clone());
    match (s.archive.communities(), es.list()) {
        (Ok(c), Ok(e)) if wants_html(&h) => html::home(&c, &e),
        (Ok(c), Ok(e)) => js(StatusCode::OK, &json!({ "communities": c, "entities": e })),
        (Err(x), _) | (_, Err(x)) => failed(&x),
    }
}

#[derive(Deserialize)]
struct Before {
    before: Option<i64>,
}

async fn community(
    State(s): State<St>,
    h: HeaderMap,
    Path(c): Path<String>,
    Query(q): Query<Before>,
) -> Response {
    gate!(s, h);
    match s.archive.threads(&c, q.before) {
        Ok(v) if wants_html(&h) => html::community(&c, &v),
        Ok(v) => js(StatusCode::OK, &json!({ "community": c, "threads": v })),
        Err(e) => failed(&e),
    }
}

async fn thread(State(s): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    gate!(s, h);
    match s.archive.thread(&id) {
        Ok((None, c)) if c.is_empty() => error(StatusCode::NOT_FOUND, "dantalion.no_thread"),
        Ok((p, c)) if wants_html(&h) => html::thread(&id, p.as_ref(), &c),
        Ok((p, c)) => js(
            StatusCode::OK,
            &json!({ "id": id, "post": p, "comments": c }),
        ),
        Err(e) => failed(&e),
    }
}

#[derive(Deserialize)]
struct Find {
    q: Option<String>,
    community: Option<String>,
}

async fn search(State(s): State<St>, h: HeaderMap, Query(f): Query<Find>) -> Response {
    gate!(s, h);
    let text = f.q.unwrap_or_default();
    let c = f.community.filter(|c| !c.is_empty());
    let hits = match Expr::parse(&text) {
        Some(e) => s.archive.search(&e, c.as_deref(), crate::browse::PAGE),
        None => Ok(vec![]),
    };
    match hits {
        Ok(v) if wants_html(&h) => html::search(&text, &v),
        Ok(v) => js(StatusCode::OK, &json!({ "q": text, "hits": v })),
        Err(e) => failed(&e),
    }
}
