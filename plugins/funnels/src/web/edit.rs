//! `/p/funnels/admin/*`, write side and panel reads (F8-08). The live permission is
//! checked before any body is parsed: lists and detail need `funnels.view`, edits
//! `funnels.edit`, a lead's status `funnels.leads`. The kernel gate adds session + CSRF.
//! Every path has 3+ segments so none matches the public `/{slug}/{pos}` patterns.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};

use super::admin::{gate, out, LEADS, R, STORE, VIEW};
use super::Web;
use crate::copy::Copy;
use crate::model::{LeadStatus, VariantState};
use crate::Error;

pub const EDIT: &str = "funnels.edit";

pub fn router(w: Web) -> Router {
    Router::new()
        .route("/admin/{slug}/detail", get(detail))
        .route("/admin/{slug}/live", post(live))
        .route("/admin/variant/{id}/copy", post(copy))
        .route("/admin/variant/{id}/duplicate", post(duplicate))
        .route("/admin/lead/{id}/status", post(status))
        .with_state(w)
}

pub(super) fn err(e: Error) -> (StatusCode, &'static str) {
    match e {
        Error::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
        Error::Duplicate => (StatusCode::CONFLICT, "taken"),
        Error::NotFound => (StatusCode::NOT_FOUND, "not_found"),
        _ => STORE,
    }
}

pub(super) fn body(b: &Bytes) -> R<Value> {
    serde_json::from_slice(b).map_err(|_| (StatusCode::BAD_REQUEST, "bad_json"))
}

pub(super) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

pub(super) fn who(w: &Web, head: &HeaderMap, perm: &str) -> R<String> {
    gate(w, head, perm)?;
    w.session
        .who(head)
        .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))
}

async fn detail(State(w): State<Web>, Path(slug): Path<String>, head: HeaderMap) -> Response {
    out(gate(&w, &head, VIEW).and_then(|()| {
        let (id, title) = w.book.funnel(&slug).map_err(err)?.ok_or(err(Error::NotFound))?;
        let mut steps = Vec::new();
        for st in w.book.steps(&id).map_err(err)? {
            let mut vs = Vec::new();
            for v in w.book.variants(&st.id).map_err(err)? {
                let c = w.book.copy(&v.id).map_err(err)?;
                vs.push(json!({
                    "id": v.id, "label": v.label, "weight": v.weight, "state": v.state.as_str(),
                    "headline": c.headline, "text": c.text, "button": c.button, "consent": c.consent,
                }));
            }
            steps.push(json!({ "id": st.id, "pos": st.pos, "kind": st.kind.as_str(), "variants": vs }));
        }
        Ok(json!({ "slug": slug, "title": title, "steps": steps }))
    }))
}

async fn live(
    State(w): State<Web>,
    Path(slug): Path<String>,
    head: HeaderMap,
    b: Bytes,
) -> Response {
    out(who(&w, &head, EDIT).and_then(|actor| {
        let on = body(&b)?
            .get("live")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let id = w
            .book
            .funnel_id(&slug)
            .map_err(err)?
            .ok_or(err(Error::NotFound))?;
        let state = if on {
            VariantState::Live
        } else {
            VariantState::Draft
        };
        let n = w.book.go_live(&actor, &id, state).map_err(err)?;
        Ok(json!({ "live": on, "changed": n }))
    }))
}

async fn copy(State(w): State<Web>, Path(id): Path<String>, head: HeaderMap, b: Bytes) -> Response {
    out(who(&w, &head, EDIT).and_then(|actor| {
        let v = body(&b)?;
        let c = Copy {
            headline: s(&v, "headline").into(),
            text: s(&v, "text").into(),
            button: s(&v, "button").into(),
            consent: s(&v, "consent").into(),
        };
        w.book.set_copy(&actor, &id, &c).map_err(err)?;
        Ok(json!({ "id": id }))
    }))
}

async fn duplicate(State(w): State<Web>, Path(id): Path<String>, head: HeaderMap) -> Response {
    out(who(&w, &head, EDIT)
        .and_then(|actor| Ok(json!({ "id": w.book.duplicate(&actor, &id).map_err(err)? }))))
}

async fn status(
    State(w): State<Web>,
    Path(id): Path<String>,
    head: HeaderMap,
    b: Bytes,
) -> Response {
    out(who(&w, &head, LEADS).and_then(|actor| {
        let st =
            LeadStatus::parse(s(&body(&b)?, "status")).ok_or(err(Error::Invalid(String::new())))?;
        w.book.set_status(&actor, &id, st).map_err(err)?;
        Ok(json!({ "id": id, "status": st.as_str() }))
    }))
}
