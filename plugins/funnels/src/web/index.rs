//! `/p/funnels/admin/index/*` (F8-08): the panel's funnel list with the starters, and a
//! new funnel from a starter. Same rules as [`super::edit`]: permission before body.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};

use super::admin::{gate, out, VIEW};
use super::edit::{body, err, s, who, EDIT};
use super::Web;
use crate::starter::STARTERS;

pub fn router(w: Web) -> Router {
    Router::new()
        .route("/admin/index/list", get(list))
        .route("/admin/index/new", post(create))
        .with_state(w)
}

async fn list(State(w): State<Web>, head: HeaderMap) -> Response {
    out(gate(&w, &head, VIEW).and_then(|()| {
        let rows = w.book.funnels().map_err(err)?;
        let rows: Vec<Value> = rows
            .iter()
            .map(|f| json!({ "slug": f.slug, "title": f.title, "live": f.live > 0 }))
            .collect();
        let starters: Vec<&str> = STARTERS.iter().map(|s| s.0).collect();
        Ok(json!({ "funnels": rows, "starters": starters }))
    }))
}

async fn create(State(w): State<Web>, head: HeaderMap, b: Bytes) -> Response {
    out(who(&w, &head, EDIT).and_then(|actor| {
        let v = body(&b)?;
        let (st, slug) = (s(&v, "starter"), s(&v, "slug"));
        w.book
            .from_starter(&actor, st, slug, s(&v, "title"))
            .map_err(err)?;
        Ok(json!({ "slug": slug }))
    }))
}
