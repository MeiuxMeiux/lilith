//! Public request routes (throttled by the host; the bot check guards the write):
//! - `POST /request {email, name, start_ms, end_ms, source?, <detail keys>, ...form}`:
//!   JSON, or a no-JS form post with typed date/start/end (`form.rs`, answers 303); capped. `202 {"ok":true,"status":"new"}`, or the typed refusal (too
//!   soon, too far, blocked, busy, limits). Spam always looks accepted.
//!   An optional `zone` (IANA) is the venue's (DS-109): typed times read in it, refused
//!   unless it is the owner tz, an offered zone or that date's tour stop.
//! - `GET /availability?from=YYYY-MM-DD&days=N` (N <= 62): owner tz, the offered
//!   `zones` and the `tour` stops, and, per date, `open` or why not. No PII.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use jiff::civil::Date;
use lilith_anansi::Verdict;
use serde_json::{json, Map, Value};

use super::model::NewRequest;
use crate::web::{error, failed, js, St};
use crate::web_gate::{public_in, throttle};

/// Largest request body.
pub const MAX_REQUEST_BODY: usize = 32 * 1024;

/// Optional form fields kept as details (anything else posted is ignored).
pub const DETAIL_KEYS: [&str; 10] = [
    "kind", "venue", "city", "setting", "guests", "sound", "phone", "budget", "message", "timezone",
];

async fn submit(State(s): State<St>, req: Request) -> Response {
    let (parts, f, form) = match public_in(&s, req, MAX_REQUEST_BODY, true).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let verdict = s.host.bot(&parts, &f.0);
    let zone = f.get("zone").unwrap_or("").trim();
    let typed = match (f.get("date"), f.get("start"), f.get("end")) {
        (Some(d), Some(a), Some(b)) => s.intake.req_rules().typed_span(zone, d, a, b).ok(),
        _ => None,
    };
    let ms = |k: &str| f.get(k).and_then(|v| v.parse::<i64>().ok());
    let (start_ms, end_ms, zone) = match (ms("start_ms"), ms("end_ms"), typed) {
        (Some(a), Some(b), _) => (a, b, zone.to_string()),
        (_, _, Some((z, a, b))) => (a, b, z),
        _ => (0, 0, zone.to_string()),
    };
    let details: Map<String, Value> = DETAIL_KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), Value::from(f.get(k)?.trim()))))
        .filter(|(_, v)| v.as_str().is_some_and(|s| !s.is_empty()))
        .collect();
    let n = NewRequest {
        email: f.get("email").unwrap_or(""),
        name: f.get("name").unwrap_or(""),
        start_ms,
        end_ms,
        details,
        source: f.get("source").unwrap_or("site:request"),
    };
    let spam = matches!(verdict, Verdict::Spam | Verdict::Tarpit);
    let res = s.intake.submit_request_at(&n, &zone, verdict);
    if form {
        let refused = res
            .as_ref()
            .err()
            .filter(|_| !spam)
            .map(|e| failed(e).status());
        return super::form::back(&parts, f.get("back"), refused);
    }
    match res {
        Ok(_) => js(
            StatusCode::ACCEPTED,
            &json!({ "ok": true, "status": "new" }),
        ),
        Err(crate::IntakeError::RequestsOff) => error(StatusCode::NOT_FOUND, "intake.requests_off"),
        Err(_) if spam => js(
            StatusCode::ACCEPTED,
            &json!({ "ok": true, "status": "new" }),
        ),
        Err(e) => failed(&e),
    }
}

fn query(q: Option<&str>) -> Option<(Date, i64)> {
    let (mut from, mut days) = (None, 31);
    for (k, v) in q.unwrap_or("").split('&').filter_map(|p| p.split_once('=')) {
        match k {
            "from" => from = v.parse::<Date>().ok(),
            "days" => days = v.parse::<i64>().ok().filter(|d| (1..=62).contains(d))?,
            _ => {}
        }
    }
    Some((from?, days))
}

async fn availability(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = throttle(&s, &req) {
        return *r;
    }
    let rules = s.intake.req_rules();
    if !rules.enabled {
        return error(StatusCode::NOT_FOUND, "intake.requests_off");
    }
    let Some((from, days)) = query(req.uri().query()) else {
        return error(StatusCode::BAD_REQUEST, "intake.bad_window");
    };
    match s.intake.availability(from, days) {
        Ok(list) => {
            let days: Vec<_> = list
                .into_iter()
                .map(|(d, why)| json!({ "date": d, "state": why }))
                .collect();
            let mut v = rules.venue_json();
            v["tz"] = json!(rules.tz);
            v["days"] = json!(days);
            js(StatusCode::OK, &v)
        }
        Err(e) => failed(&e),
    }
}

/// The public request routes plus the admin request routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/request", post(submit))
        .route("/availability", get(availability))
        .with_state(st.clone())
        .merge(super::web_admin::router(st.clone()))
        .merge(super::web_preset::router(st))
}
