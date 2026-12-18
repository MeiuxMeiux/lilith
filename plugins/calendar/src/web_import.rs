//! `/admin/import` (under `/p/calendar`): the owner's private ICS address.
//! - `GET` says whether one is set and how the last sync went (never the address).
//! - `PUT {url}` checks ([`crate::check_url`]), seals and stores it; the next tick syncs.
//! - `DELETE` clears it; imported busy time stops counting at once.
//!
//! The host's plugin gate asked for a session (401) and CSRF on writes (403); the
//! [`FeedGate`] asks for [`crate::MANAGE_PERM`] (403), and a fresh step-up on writes.
//! Audit rows carry the action only: the address never reaches a log or an answer.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};

use crate::provider::Health;
use crate::source::{Seal, IMPORT_HOSTS, MAX_URL};
use crate::store::Calendar;
use crate::web_admin::{FeedGate, Refused};

/// Audit actions of the import writes.
pub const IMPORT_SET: &str = "calendar.import.set";
pub const IMPORT_CLEAR: &str = "calendar.import.clear";

#[derive(Clone)]
struct St {
    cal: Calendar,
    gate: Arc<dyn FeedGate>,
    seal: Arc<dyn Seal>,
}

/// The import routes over `cal`; `seal` is the host vault (purpose `import`).
pub fn import_admin(cal: Calendar, gate: Arc<dyn FeedGate>, seal: Arc<dyn Seal>) -> Router {
    Router::new()
        .route("/admin/import", get(read).put(set).delete(clear))
        .with_state(St { cal, gate, seal })
}

fn js(code: StatusCode, v: Value) -> Response {
    let ct = (header::CONTENT_TYPE, "application/json");
    (
        code,
        [ct, (header::CACHE_CONTROL, "no-store")],
        v.to_string(),
    )
        .into_response()
}

pub(crate) fn refused(why: Refused) -> Response {
    let (code, msg) = match why {
        Refused::SignIn => (StatusCode::UNAUTHORIZED, "sign_in_required"),
        Refused::StepUp => (StatusCode::UNAUTHORIZED, "step_up_required"),
        Refused::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
        Refused::Broken => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    let mut r = js(code, json!({ "error": msg }));
    if why == Refused::StepUp {
        // Same hint as lilith-auth: the admin shell prompts for step-up, then retries.
        let hint = HeaderValue::from_static("StepUp max_age=300");
        r.headers_mut().insert(header::WWW_AUTHENTICATE, hint);
    }
    r
}

fn internal() -> Response {
    refused(Refused::Broken)
}

/// The banner state as JSON: `state` is off, ok, stale or failing.
fn view(cal: &Calendar) -> crate::Result<Value> {
    let h = cal.import_health()?;
    let (state, good, error) = match h {
        Health::Off => ("off", 0, String::new()),
        Health::Ok { last_good_ms } => ("ok", last_good_ms, String::new()),
        Health::Stale {
            last_good_ms,
            error,
        } => ("stale", last_good_ms, error),
        Health::Failing { error } => ("failing", 0, error),
    };
    let (last_try, _, _, _) = cal.state()?;
    let count = if state == "off" {
        0
    } else {
        cal.import_count()?
    };
    Ok(json!({
        "set": state != "off", "state": state, "last_good_ms": good,
        "last_try_ms": last_try, "error": error, "count": count,
        "hosts": IMPORT_HOSTS, "max_url": MAX_URL,
    }))
}

async fn read(State(st): State<St>, req: Request) -> Response {
    if let Err(why) = st.gate.viewer(&req) {
        return refused(why);
    }
    view(&st.cal).map_or_else(|_| internal(), |v| js(StatusCode::OK, v))
}

async fn set(State(st): State<St>, req: Request) -> Response {
    let actor = match st.gate.manager(&req) {
        Ok(a) => a,
        Err(why) => return refused(why),
    };
    let body = axum::body::to_bytes(req.into_body(), MAX_URL + 256).await;
    let url = body
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["url"].as_str().map(str::to_string));
    let Some(url) = url else {
        return js(StatusCode::BAD_REQUEST, json!({ "error": "bad_body" }));
    };
    match st.cal.set_import(&url, st.seal.as_ref()) {
        Ok(()) => {}
        // The checker's reasons never echo the address (scheme, host, length).
        Err(crate::CalError::Invalid(why)) => {
            return js(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "error": "invalid", "why": why }),
            )
        }
        Err(_) => return internal(),
    }
    if st.gate.audit(&actor, IMPORT_SET).is_err() {
        return internal();
    }
    view(&st.cal).map_or_else(|_| internal(), |v| js(StatusCode::OK, v))
}

async fn clear(State(st): State<St>, req: Request) -> Response {
    let actor = match st.gate.manager(&req) {
        Ok(a) => a,
        Err(why) => return refused(why),
    };
    let done = st.cal.clear_import().map_err(|e| e.to_string());
    if done
        .and_then(|()| st.gate.audit(&actor, IMPORT_CLEAR))
        .is_err()
    {
        return internal();
    }
    view(&st.cal).map_or_else(|_| internal(), |v| js(StatusCode::OK, v))
}
