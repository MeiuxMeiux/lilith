//! Admin routes: a live session (401), then `intake.manage` read live and CSRF on
//! writes (403). Every write, its event row and its audit row commit in one transaction.
//! - `GET /admin/inquiries?status=&limit=&before=`: newest first, paged by cursor.
//! - `POST /admin/inquiries/{id}/quote {request, valid_days}`: price live (lilith-pricing),
//!   freeze a revision, mint its link; the token is returned once, only its hash kept.
//! - `POST /admin/inquiries/{id}/transition {action: close|spam|restore}`.

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_pricing::QuoteRequest;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::machine::Action;
use crate::web::{error, failed, js, St};
use crate::web_gate::{admin, admin_body};
use crate::{tx, web_token, IntakeError, MAX_VALID_MS};

/// Largest admin body.
pub const MAX_ADMIN_BODY: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuoteBody {
    request: QuoteRequest,
    valid_days: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    action: String,
}

async fn list(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = admin(&s, &req, false) {
        return *r;
    }
    crate::web_page::list(&s, req.uri().query())
}

async fn quote(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    let (who, b) = match admin_body::<QuoteBody>(&s, req, MAX_ADMIN_BODY).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Ok(id) = id.parse::<Ulid>() else {
        return error(StatusCode::NOT_FOUND, "intake.unknown");
    };
    let valid_ms = b.valid_days.saturating_mul(86_400_000);
    if !(1..=MAX_VALID_MS).contains(&valid_ms) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "intake.invalid");
    }
    let Some((book, policy)) = s.host.prices() else {
        return error(StatusCode::CONFLICT, "intake.no_prices");
    };
    let q = match lilith_pricing::quote(&book, &b.request, &policy) {
        Ok(q) => q,
        Err(e) => return failed(&IntakeError::Pricing(e)),
    };
    let (Ok(snapshot), Some((token, hash))) = (serde_json::to_string(&q), web_token::fresh())
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let (now, qid) = (s.intake.now(), Ulid::new());
    let expires_ms = now.saturating_add(valid_ms);
    let r = s.intake.store.write(|t| {
        let step = match tx::plan(t, id, Action::Quote) {
            Ok(v) => v,
            Err(e) => return Ok(Err(e)),
        };
        let (rev,) = t.one::<(i64,)>(
            "SELECT COALESCE(MAX(rev), 0) + 1 FROM intake_quotes WHERE inquiry_id = ?1",
            [id],
        )?;
        t.execute(
            "INSERT INTO intake_quotes
             (id, inquiry_id, rev, snapshot, total_cents, created_ms, expires_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (qid, id, rev, &snapshot, q.total_cents, now, expires_ms),
        )?;
        tx::apply(t, id, Action::Quote, step, now)?;
        web_token::insert(t, &hash, qid, id, now)?;
        let data = json!({ "quote": qid.to_string(), "rev": rev, "total_cents": q.total_cents,
            "expires_ms": expires_ms });
        (s.audit)(
            t,
            &who.id,
            "intake.quote",
            &id.to_string(),
            &data.to_string(),
        )?;
        Ok(Ok(rev))
    });
    match r {
        Ok(Ok(rev)) => js(
            StatusCode::OK,
            &json!({ "quote": qid.to_string(), "rev": rev, "total_cents": q.total_cents,
                "expires_ms": expires_ms, "token": token }),
        ),
        Ok(Err(e)) => failed(&e),
        Err(e) => failed(&IntakeError::Store(e)),
    }
}

async fn transition(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    let (who, m) = match admin_body::<Move>(&s, req, MAX_ADMIN_BODY).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Ok(id) = id.parse::<Ulid>() else {
        return error(StatusCode::NOT_FOUND, "intake.unknown");
    };
    let action = match m.action.as_str() {
        "close" => Action::Close,
        "spam" => Action::MarkSpam,
        "restore" => Action::Restore,
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "intake.invalid"),
    };
    let now = s.intake.now();
    let r = s.intake.store.write(|t| {
        let step = match tx::plan(t, id, action) {
            Ok(v) => v,
            Err(e) => return Ok(Err(e)),
        };
        tx::apply(t, id, action, step, now)?;
        let data = json!({ "from": step.0.as_str(), "to": step.1.as_str() }).to_string();
        let what = format!("intake.{}", action.as_str());
        (s.audit)(t, &who.id, &what, &id.to_string(), &data)?;
        Ok(Ok(step.1))
    });
    match r {
        Ok(Ok(to)) => js(StatusCode::OK, &json!({ "status": to.as_str() })),
        Ok(Err(e)) => failed(&e),
        Err(e) => failed(&IntakeError::Store(e)),
    }
}

/// The admin routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/inquiries", get(list))
        .route("/admin/inquiries/{id}/quote", post(quote))
        .route("/admin/inquiries/{id}/transition", post(transition))
        .with_state(st)
}
