//! `/p/waivers/api/*`: the kernel gate demands a session (CSRF off GET) but on the public text.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

pub use crate::host::Host;
use crate::model::Error;
use crate::{routes_admin, routes_member, routes_staff, Waivers};

pub const MANAGE: &str = "waivers.manage";
pub const VERIFY: &str = "waivers.verify";

pub(crate) type St = (Waivers, Arc<dyn Host>);
pub(crate) type R<T> = Result<T, (StatusCode, &'static str)>;

pub fn router(w: Waivers, host: Arc<dyn Host>) -> Router {
    let st = (w, host);
    Router::new()
        .route("/api/docs/{slug}", get(current))
        .route("/api/valid", get(valid))
        .merge(routes_member::router())
        .merge(routes_staff::router())
        .merge(routes_admin::router(&st))
        .with_state(st)
}

pub(crate) fn out(r: R<Value>) -> Response {
    let (code, body) = match r {
        Ok(v) => (StatusCode::OK, v),
        Err((code, why)) => (code, json!({"ok": false, "error": why})),
    };
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub(crate) fn fail(e: Error) -> (StatusCode, &'static str) {
    let code = match e {
        Error::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
        Error::Unknown => StatusCode::NOT_FOUND,
        Error::Exists | Error::NotLatest | Error::Revoked => StatusCode::CONFLICT,
        Error::Expired => StatusCode::GONE,
        Error::Forbidden => StatusCode::FORBIDDEN,
        Error::Objects(_) | Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (code, e.word())
}

/// The signed-in member holding `perm` who has also passed a fresh step-up.
pub(crate) fn gate_stepped(st: &St, head: &HeaderMap, perm: &str) -> R<String> {
    let who = gate(st, head, Some(perm))?;
    if !st.1.stepped_up(head) {
        return Err((StatusCode::FORBIDDEN, "step_up"));
    }
    Ok(who)
}

/// The signed-in member, holding `perm` when one is named.
pub(crate) fn gate(st: &St, head: &HeaderMap, perm: Option<&str>) -> R<String> {
    let who =
        st.1.who(head)
            .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if perm.is_some_and(|p| !st.1.can(&who, p)) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok(who)
}

/// The current text; signed in, also who the member may sign for (with their status at
/// now) and the document's attestation setting.
async fn current(State(st): State<St>, head: HeaderMap, Path(slug): Path<String>) -> Response {
    out((|| {
        let v = st.0.current(&slug).map_err(fail)?;
        let now = (st.0.clock)();
        let deps: Vec<Value> = match st.1.who(&head) {
            Some(who) => {
                st.1.dependents(&who)
                    .into_iter()
                    .map(|d| {
                        let hit = st.0.valid_for(&d.id, &slug, now).ok().flatten();
                        json!({"id": d.id, "name": d.name, "signed": hit.is_some(),
                       "expires_ms": hit.map(|s| s.expires_ms)})
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let attest = st.0.attest_cfg(&slug).map_err(fail)?;
        Ok(
            json!({"slug": v.slug, "title": v.title, "n": v.n, "body_md": v.body_md,
                  "sha256": v.sha256, "published_ms": v.published_ms,
                  "dependents": deps, "attest": attest}),
        )
    })())
}

#[derive(Deserialize)]
struct ValidQ {
    dependent: String,
    doc: String,
    at: Option<i64>,
}

async fn valid(State(st): State<St>, head: HeaderMap, Query(q): Query<ValidQ>) -> Response {
    out((|| {
        let who = gate(&st, &head, None)?;
        if !st.1.may_sign(&who, &q.dependent) && !st.1.can(&who, VERIFY) {
            return Err((StatusCode::FORBIDDEN, "forbidden"));
        }
        let at = q.at.unwrap_or_else(|| (st.0.clock)());
        let hit = st.0.valid_for(&q.dependent, &q.doc, at).map_err(fail)?;
        Ok(json!({"ok": true, "valid": hit.is_some(), "signature": hit.map(|s| s.id)}))
    })())
}
