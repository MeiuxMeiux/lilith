//! `/p/runs/api/*`. Public: the run summaries (counts only). Everything else needs a
//! session (the kernel gate, CSRF off GET) and a live permission check here. Errors are
//! `{ ok: false, error: <word> }`.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::model::Error;
use crate::web_day::St as DaySt;
use crate::{web_admin, web_public, Host, Runs};

pub const BOOK: &str = "runs.book";
pub const MANAGE: &str = "runs.manage";
/// Day-of routes: held on top of the crew assignment, so taking the role (or the grant)
/// away cuts a still-assigned member off the manifests (allergies, guardian phones).
pub const DAY: &str = "runs.day.view";

pub(crate) type St = (Runs, Arc<dyn Host>);
pub(crate) type R<T> = Result<T, (StatusCode, &'static str)>;

pub fn router(r: Runs, host: Arc<dyn Host>) -> Router {
    let st: St = (r, host);
    Router::new()
        .merge(web_public::router())
        .merge(web_admin::router())
        .merge(crate::web_badge::router())
        .merge(crate::report::web::router())
        .route_layer(from_fn_with_state(st.clone(), staff_first))
        .with_state(st)
}

/// R1: `/api/admin/*` checks `runs.manage` before any extractor reads the body or query, so a
/// member gets 403, never a 400/422 naming fields. The handlers still gate (belt and braces).
async fn staff_first(State(st): State<St>, req: Request, next: Next) -> Response {
    if req.uri().path().contains("/api/admin/") {
        if let Err(e) = gate(&st, req.headers(), MANAGE) {
            return out(Err(e));
        }
    }
    next.run(req).await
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
        Error::Invalid(_) | Error::UseReadiness | Error::Coupon => StatusCode::UNPROCESSABLE_ENTITY,
        Error::NotGuardian | Error::Closed => StatusCode::FORBIDDEN,
        Error::Unknown => StatusCode::NOT_FOUND,
        Error::Full
        | Error::Overlap(_)
        | Error::Duplicate
        | Error::Gate(_)
        | Error::Expired
        | Error::AddonFull
        | Error::State => StatusCode::CONFLICT,
        Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (code, e.word())
}

/// The signed-in member holding `perm`.
pub(crate) fn gate(st: &St, head: &HeaderMap, perm: &str) -> R<String> {
    let who =
        st.1.who(head)
            .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if !st.1.can(&who, perm) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok(who)
}

pub(crate) fn val<T: serde::Serialize>(r: crate::Result<T>) -> R<Value> {
    r.map(|v| json!({"ok": true, "data": v})).map_err(fail)
}

/// R1: a day-of route on one run checks the member crews it before any extractor reads the
/// body, so a stranger to the run gets 403, never a 422 naming fields. The handlers still gate.
pub(crate) async fn crew_first(State(st): State<DaySt>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let run = path
        .split("/api/day/runs/")
        .nth(1)
        .and_then(|t| t.split('/').next());
    if let Some(run) = run.filter(|r| !r.is_empty()) {
        let m = match day_member(&st, req.headers()) {
            Ok(m) => m,
            Err(e) => return out(Err(e)),
        };
        if st.2.role(&m, run).is_none() {
            return out(Err((StatusCode::FORBIDDEN, "not_assigned")));
        }
    }
    next.run(req).await
}

/// The signed-in member holding [`DAY`] (401 signed out, 403 without it); the run
/// assignment is checked on top by the caller.
pub(crate) fn day_member(st: &DaySt, head: &HeaderMap) -> R<String> {
    let m =
        st.1.who(head)
            .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if !st.1.can(&m, DAY) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok(m)
}
