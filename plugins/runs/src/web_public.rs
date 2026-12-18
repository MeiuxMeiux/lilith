//! Public and member routes. Public: run summaries (seats left, never who). Member
//! (`runs.book`): hold, waitlist, accept an offer, confirm, cancel, own seats; only for
//! their own dependents, and every member write is refused while booking is off. A member
//! confirm goes through the checks gate ([`crate::Runs::confirm_checked`]): an unmet
//! required check is a 409 naming them, audited; only staff can override.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use axum::body::Bytes;

use crate::cancel::Want;
use crate::model::Error;
use crate::tx::Ask;
use crate::web::{fail, gate, out, val, St, BOOK, R};

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/runs", get(list))
        .route("/api/runs/{id}", get(one))
        .route("/api/runs/{id}/hold", post(hold))
        .route("/api/runs/{id}/waitlist", post(wait))
        .route("/api/waitlist/{id}/accept", post(accept))
        .route("/api/seats/{id}/confirm", post(confirm))
        .route("/api/seats/{id}/cancel", post(cancel))
        .route("/api/me/seats", get(mine))
}

async fn list(State(st): State<St>) -> Response {
    out(val(st.0.public_runs()))
}

async fn one(State(st): State<St>, Path(id): Path<String>) -> Response {
    out(val(st.0.summary(&id)))
}

/// A member allowed to write now: signed in, `runs.book`, booking switch on.
pub(crate) fn writer(st: &St, head: &HeaderMap) -> R<String> {
    let who = gate(st, head, BOOK)?;
    match st.0.config() {
        Ok(c) if c.booking_enabled => Ok(who),
        Ok(_) => Err((StatusCode::FORBIDDEN, "booking_closed")),
        Err(e) => Err(fail(e)),
    }
}

fn owns(st: &St, who: &str, dep: &str) -> R<()> {
    if st.1.owns(who, dep) {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, "not_guardian"))
    }
}

async fn hold(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(a): Json<Ask>,
) -> Response {
    out((|| {
        let who = writer(&st, &h)?;
        owns(&st, &who, &a.dependent)?;
        val(st.0.hold(&id, &who, &a))
    })())
}

#[derive(Deserialize)]
struct Dep {
    dependent: String,
}

async fn wait(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(d): Json<Dep>,
) -> Response {
    out((|| {
        let who = writer(&st, &h)?;
        owns(&st, &who, &d.dependent)?;
        val(st.0.join_waitlist(&id, &who, &d.dependent))
    })())
}

async fn accept(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(a): Json<Ask>,
) -> Response {
    out((|| {
        let who = writer(&st, &h)?;
        val(st.0.accept_offer(&id, &who, &a))
    })())
}

/// The seat, if it is the member's own.
fn own_seat(st: &St, who: &str, id: &str) -> R<()> {
    match st.0.seat(id) {
        Ok(s) if s.guardian == who => Ok(()),
        Ok(_) => Err((StatusCode::NOT_FOUND, "not_found")),
        Err(e) => Err(fail(e)),
    }
}

async fn confirm(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    let who = match writer(&st, &h).and_then(|w| own_seat(&st, &w, &id).map(|_| w)) {
        Ok(w) => w,
        Err(e) => return out(Err(e)),
    };
    match st.0.confirm_checked(&id, &who) {
        Err(Error::Gate(unmet)) => {
            let body = json!({ "ok": false, "error": "requirements", "unmet": unmet });
            let no = [(header::CACHE_CONTROL, "no-store")];
            (StatusCode::CONFLICT, no, Json(body)).into_response()
        }
        r => out(val(r)),
    }
}

/// Guardian cancel under the seat's accepted policy ([`crate::Runs::cancel_pick`]), never
/// the tier table (DD-45). Optional body `{"want": "refund"|"credit"}`; reply = seat + credit.
async fn cancel(State(st): State<St>, h: HeaderMap, Path(id): Path<String>, b: Bytes) -> Response {
    out((|| {
        let who = writer(&st, &h)?;
        own_seat(&st, &who, &id)?;
        let want: Option<Want> = serde_json::from_slice::<Value>(&b)
            .ok()
            .and_then(|v| serde_json::from_value(v["want"].clone()).ok());
        val(st.0.cancel_pick(&id, want, &who).map(|o| {
            let mut v = json!(o.seat);
            v["credit_cents"] = json!(o.credit_cents);
            v
        }))
    })())
}

async fn mine(State(st): State<St>, h: HeaderMap) -> Response {
    let r: R<Value> = gate(&st, &h, BOOK).and_then(|who| val(st.0.my_seats(&who)));
    out(r)
}
