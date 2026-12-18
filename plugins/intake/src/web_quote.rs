//! The client's quote link (throttled; the token is the only key, 128 random bits):
//! - `GET /quote/{token}`: the frozen quote as priced, its expiry (an expired quote is
//!   shown, marked expired), whether a newer revision replaced it, and the booking if
//!   one exists. No contact details. Unknown or malformed token: 404.
//! - `POST /quote/{token}/book {slot}` (JSON, bot check, member CSRF): book `slot` (UTC
//!   ms) under the live rules. Taken slot, full day or already booked: 409 typed;
//!   expired: 410; a replaced revision: 410 `intake.quote_superseded`.

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_anansi::Verdict;
use lilith_store::Ulid;
use serde_json::json;

use crate::web::{error, failed, js, St};
use crate::web_gate::{boxed, public_write, throttle, Out};
use crate::web_token;

/// Largest booking body (the slot plus the bot check's form fields).
pub const MAX_BOOK_BODY: usize = 4 * 1024;

/// `(quote, inquiry, superseded)` for a token, or the 404 / 500 to send.
fn resolve(s: &St, tok: &str) -> Out<(Ulid, Ulid, bool)> {
    let found = web_token::find(&s.intake.store, tok)
        .map_err(|_| boxed(StatusCode::INTERNAL_SERVER_ERROR.into_response()))?;
    let Some((qid, iid)) = found else {
        return Err(boxed(error(StatusCode::NOT_FOUND, "intake.no_quote")));
    };
    let latest = s.intake.latest_quote(iid).map_err(|e| boxed(failed(&e)))?;
    Ok((qid, iid, latest.is_none_or(|q| q.id != qid)))
}

async fn view(State(s): State<St>, Path(tok): Path<String>, req: Request) -> Response {
    if let Err(r) = throttle(&s, &req) {
        return *r;
    }
    let (qid, iid, superseded) = match resolve(&s, &tok) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let read = s.intake.store.read(|t| {
        let q = t.one::<(i64, String, i64, i64)>(
            "SELECT rev, snapshot, total_cents, expires_ms FROM intake_quotes WHERE id = ?1",
            [qid],
        )?;
        let (status,) =
            t.one::<(String,)>("SELECT status FROM intake_inquiries WHERE id = ?1", [iid])?;
        let b = t.opt::<(i64, i64, String)>(
            "SELECT start_ms, end_ms, tz FROM intake_bookings WHERE inquiry_id = ?1",
            [iid],
        )?;
        Ok((q, status, b))
    });
    let Ok(((rev, snap, total, expires_ms), status, booking)) = read else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let quote: serde_json::Value = serde_json::from_str(&snap).unwrap_or_default();
    let booking = booking.map(|(a, b, tz)| json!({ "start_ms": a, "end_ms": b, "tz": tz }));
    let body = json!({
        "rev": rev,
        "quote": quote,
        "total_cents": total,
        "expires_ms": expires_ms,
        "expired": expires_ms <= s.intake.now(),
        "superseded": superseded,
        "status": status,
        "booking": booking,
    });
    js(StatusCode::OK, &body)
}

async fn book(State(s): State<St>, Path(tok): Path<String>, req: Request) -> Response {
    let (parts, f) = match public_write(&s, req, MAX_BOOK_BODY).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    if matches!(s.host.bot(&parts, &f.0), Verdict::Spam | Verdict::Tarpit) {
        return error(StatusCode::FORBIDDEN, "intake.refused");
    }
    let Some(slot) = f.get("slot").and_then(|v| v.parse::<i64>().ok()) else {
        return error(StatusCode::BAD_REQUEST, "intake.bad_body");
    };
    let (_, iid, superseded) = match resolve(&s, &tok) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    if superseded {
        return error(StatusCode::GONE, "intake.quote_superseded");
    }
    match s.intake.book(iid, slot) {
        Ok(b) => js(
            StatusCode::OK,
            &json!({
                "start_ms": b.start_ms, "end_ms": b.end_ms, "day": b.day, "tz": b.tz,
            }),
        ),
        Err(e) => failed(&e),
    }
}

/// The quote link routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/quote/{token}", get(view))
        .route("/quote/{token}/book", post(book))
        .with_state(st)
}
