//! Public routes (strangers welcome, every one throttled by the host):
//! - `POST /inquiry {contact, need, source?, ...form fields}`: JSON only, body capped,
//!   bot check over the fields. Always a neutral `202 {"ok":true}` once past the gates,
//!   so spam and real look alike; the verdict decides new, new + flagged, or spam.
//! - `GET /slots?from=&to=` (UTC ms, at most 31 days): free slots under the rules saved
//!   right now (hours, blocked dates, lead time, day cap, existing bookings). No PII.

use std::collections::HashMap;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use jiff::Timestamp;
use lilith_anansi::Verdict;
use serde_json::json;

use crate::web::{error, failed, js, St};
use crate::web_gate::{public_write, throttle};
use crate::{check_slot, IntakeError, NewInquiry, Rules};

/// Largest inquiry body (need is up to 4000 characters of any script).
pub const MAX_INQUIRY_BODY: usize = 24 * 1024;
/// Widest slot window one request may ask for.
pub const MAX_WINDOW_MS: i64 = 31 * 86_400_000;

async fn inquiry(State(s): State<St>, req: Request) -> Response {
    let (parts, f) = match public_write(&s, req, MAX_INQUIRY_BODY).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let verdict = s.host.bot(&parts, &f.0);
    let n = NewInquiry {
        contact: f.get("contact").unwrap_or(""),
        need: f.get("need").unwrap_or(""),
        source: f.get("source").unwrap_or(""),
    };
    let neutral = || js(StatusCode::ACCEPTED, &json!({ "ok": true }));
    match s.intake.submit(&n, verdict) {
        Ok(_) => neutral(),
        // A bot learns nothing from validation: spam and traps always look accepted.
        Err(IntakeError::Invalid(_)) if matches!(verdict, Verdict::Spam | Verdict::Tarpit) => {
            neutral()
        }
        Err(e) => failed(&e),
    }
}

/// `(from, to)` from the query; `None` if missing, malformed or too wide.
fn window(q: Option<&str>) -> Option<(i64, i64)> {
    let (mut from, mut to) = (None, None);
    for (k, v) in q.unwrap_or("").split('&').filter_map(|p| p.split_once('=')) {
        match k {
            "from" => from = Some(v.parse::<i64>().ok()?),
            "to" => to = Some(v.parse::<i64>().ok()?),
            _ => {}
        }
    }
    let (from, to) = (from?, to?);
    (from >= 0 && to > from && to - from <= MAX_WINDOW_MS).then_some((from, to))
}

/// Every free `[start, end)` inside `[from, to)` under `r` at `now`: each candidate
/// steps from opening time and must pass the same `check_slot` booking uses.
pub(crate) fn free(
    r: &Rules,
    now: i64,
    (from, to): (i64, i64),
    booked: &[(i64, i64)],
    per_day: &HashMap<String, i64>,
) -> Option<Vec<(i64, i64)>> {
    let local = |ms: i64| {
        Some(
            Timestamp::from_millisecond(ms)
                .ok()?
                .to_zoned(r.zone.clone()),
        )
    };
    let (mut d, last) = (local(from)?.date(), local(to)?.date());
    let mut out = Vec::new();
    while d <= last {
        let wd = usize::try_from(d.weekday().to_monday_zero_offset()).ok()?;
        if let Some((open, _)) = r.hours[wd] {
            let open = d.to_datetime(open).to_zoned(r.zone.clone()).ok()?;
            let mut ms = open.timestamp().as_millisecond();
            while local(ms)?.date() == d && ms < to {
                let fits = check_slot(r, now, ms).is_ok_and(|s| {
                    s.start_ms >= from
                        && s.end_ms <= to
                        && per_day.get(&s.day).copied().unwrap_or(0) < i64::from(r.max_per_day)
                        && !booked.iter().any(|&(a, b)| a < s.end_ms && s.start_ms < b)
                });
                if fits {
                    out.push((ms, ms + r.slot_ms));
                }
                ms += r.slot_ms;
            }
        }
        d = d.tomorrow().ok()?;
    }
    Some(out)
}

async fn slots(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = throttle(&s, &req) {
        return *r;
    }
    let Some(w) = window(req.uri().query()) else {
        return error(StatusCode::BAD_REQUEST, "intake.bad_window");
    };
    let (rules, now) = (s.intake.rules(), s.intake.now());
    let pad = 2 * 86_400_000;
    let read = s.intake.store.read(|t| {
        t.all::<(String, i64)>(
            "SELECT day, COUNT(*) FROM intake_bookings
             WHERE start_ms < ?2 AND ?1 < end_ms GROUP BY day",
            (w.0 - pad, w.1 + pad),
        )
    });
    let (Ok(days), Ok(booked)) = (read, s.intake.booked(w.0, w.1)) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let per_day: HashMap<String, i64> = days.into_iter().collect();
    let Some(list) = free(&rules, now, w, &booked, &per_day) else {
        return error(StatusCode::BAD_REQUEST, "intake.bad_window");
    };
    let slots: Vec<_> = list
        .into_iter()
        .map(|(a, b)| json!({ "start_ms": a, "end_ms": b }))
        .collect();
    let body = json!({ "tz": rules.tz, "slot_minutes": rules.slot_ms / 60_000, "slots": slots });
    js(StatusCode::OK, &body)
}

/// The public form and slot routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/inquiry", post(inquiry))
        .route("/slots", get(slots))
        .with_state(st)
}
