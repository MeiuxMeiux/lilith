//! `/p/household/api/*`: the kernel gate demands a session (CSRF off GET); here each
//! route also checks its permission live. Errors are `{ ok: false, error: <word> }`
//! with the words the portal and staff panel map to plain language.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::model::Error;
pub use crate::ports::Host;
use crate::{routes_admin, routes_files, routes_own, routes_profile, Household};

pub const OWN: &str = "household.own";
pub const VIEW: &str = "household.view";
pub const MEDICAL: &str = "household.medical.view";
pub const MANAGE: &str = "household.manage";

pub(crate) type St = (Household, Arc<dyn Host>);
pub(crate) type R<T> = Result<T, (StatusCode, &'static str)>;

pub fn router(h: Household, host: Arc<dyn Host>) -> Router {
    let st = (h, host);
    Router::new()
        .merge(routes_own::router())
        .merge(routes_admin::router(&st))
        .merge(routes_profile::router())
        .merge(routes_files::router())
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
        Error::Invalid(_) | Error::ConsentRequired | Error::Reason => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        Error::NotGuardian => StatusCode::FORBIDDEN,
        Error::Unknown => StatusCode::NOT_FOUND,
        Error::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        Error::BadType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        Error::Limited => StatusCode::TOO_MANY_REQUESTS,
        Error::Seal(_) | Error::Objects(_) | Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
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

/// R1: the admin routes' layer: any staff perm, checked before an extractor reads the body.
pub(crate) async fn staff_first(State(st): State<St>, req: Request, next: Next) -> Response {
    let h = req.headers();
    match gate(&st, h, VIEW)
        .or_else(|_| gate(&st, h, MEDICAL))
        .or_else(|_| gate(&st, h, MANAGE))
    {
        Ok(_) => next.run(req).await,
        Err(e) => out(Err(e)),
    }
}
