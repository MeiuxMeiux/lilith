//! `/p/funnels/admin/*`, read side. The kernel gate already demands a session; each
//! handler checks the live permission: stats need `funnels.view`, leads `funnels.leads`.
//! Leads only ever leave masked.

use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use super::Web;
use crate::stats::{day_of, rate};

pub const VIEW: &str = "funnels.view";
pub const LEADS: &str = "funnels.leads";
/// Default window: the last 30 days.
const WINDOW: i64 = 29;

pub(super) type R<T> = Result<T, (StatusCode, &'static str)>;
pub(super) const STORE: (StatusCode, &str) = (StatusCode::INTERNAL_SERVER_ERROR, "store");

pub fn router(w: Web) -> Router {
    Router::new()
        .route("/admin/{slug}/stats", get(stats))
        .route("/admin/{slug}/leads", get(leads))
        .with_state(w)
}

pub(super) fn out(r: R<Value>) -> Response {
    let (code, body) = match r {
        Ok(v) => (StatusCode::OK, json!({ "ok": true, "data": v })),
        Err((code, why)) => (code, json!({ "ok": false, "error": why })),
    };
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub(super) fn gate(w: &Web, head: &HeaderMap, perm: &str) -> R<()> {
    let who = w
        .session
        .who(head)
        .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if !w.session.can(&who, perm) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok(())
}

fn funnel(w: &Web, slug: &str) -> R<String> {
    let f = w.book.funnel(slug).map_err(|_| STORE)?;
    f.map(|(id, _)| id)
        .ok_or((StatusCode::NOT_FOUND, "no_funnel"))
}

/// Day `key` from the query (days since the epoch).
fn arg(q: &Option<String>, key: &str) -> R<Option<i64>> {
    let v = q.as_deref().and_then(|q| {
        q.split('&')
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
    });
    v.map(|d| d.parse().map_err(|_| (StatusCode::BAD_REQUEST, "bad_day")))
        .transpose()
}

async fn stats(
    State(w): State<Web>,
    Path(slug): Path<String>,
    head: HeaderMap,
    RawQuery(q): RawQuery,
) -> Response {
    out(gate(&w, &head, VIEW).and_then(|()| {
        let id = funnel(&w, &slug)?;
        let to = arg(&q, "to")?.unwrap_or_else(|| day_of((w.book.now)()));
        let from = arg(&q, "from")?.unwrap_or(to - WINDOW).min(to);
        let steps = w.book.stats(&id, from, to).map_err(|_| STORE)?;
        let first = steps.first().map_or(0, |s| s.views);
        let leads: i64 = steps.iter().map(|s| s.leads).sum();
        let rows: Vec<Value> = steps
            .iter()
            .map(|s| {
                let vs: Vec<Value> = s
                    .variants
                    .iter()
                    .map(|t| {
                        json!({
                            "id": t.id, "label": t.label, "views": t.views, "leads": t.leads,
                            "rate": rate(t.leads, t.views),
                        })
                    })
                    .collect();
                json!({
                    "id": s.step.id, "pos": s.step.pos, "kind": s.step.kind.as_str(),
                    "views": s.views, "leads": s.leads, "rate": rate(s.leads, s.views),
                    "reach": rate(s.views, first), "variants": vs,
                })
            })
            .collect();
        Ok(
            json!({ "from": from, "to": to, "steps": rows, "leads": leads,
                   "conversion": rate(leads, first) }),
        )
    }))
}

async fn leads(State(w): State<Web>, Path(slug): Path<String>, head: HeaderMap) -> Response {
    out(gate(&w, &head, LEADS).and_then(|()| {
        let id = funnel(&w, &slug)?;
        let rows = w.book.leads(&id).map_err(|_| STORE)?;
        let rows: Vec<Value> = rows.iter().map(|l| json!({
            "id": l.id, "variant": l.variant, "email": l.masked, "status": l.status.as_str(),
        })).collect();
        Ok(json!({ "leads": rows }))
    }))
}
