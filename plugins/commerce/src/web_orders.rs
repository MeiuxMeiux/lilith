//! Staff order routes; each change and its audit row commit in one transaction.
//!
//! - `POST /admin/orders/{id}/act` {action: pay | cancel}: `commerce.fulfil`.
//! - `POST /admin/orders/{id}/fulfil` {step: start | complete | tracking, text}:
//!   `commerce.fulfil`, through the driver chosen at checkout.
//! - `POST /admin/orders/{id}/payment` {to}: `commerce.finance` + a fresh step-up.
//! - `POST /admin/orders/{id}/refund` {reason}: `commerce.finance` + a fresh step-up;
//!   payment -> refunded and order refund_pending -> refunded together, or neither.

use std::future::Future;

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use lilith_pay::Status as Pay;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::error::refuse;
use crate::machine::parse_pay;
use crate::web::{error, St};
use crate::web_gate::{admit, boxed, commit, Out};
use crate::web_host::{FINANCE_PERM, FULFIL_PERM};
use crate::{Action, CommerceError};

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/admin/orders/{id}/act", post(act))
        .route("/admin/orders/{id}/fulfil", post(fulfil))
        .route("/admin/orders/{id}/payment", post(payment))
        .route("/admin/orders/{id}/refund", post(refund))
        .with_state(s)
}

/// Await a handler body whose refusals are responses.
pub(crate) async fn run(f: impl Future<Output = Out<Response>>) -> Response {
    f.await.unwrap_or_else(|r| *r)
}

/// A path id, or 404 (a malformed id is no id).
pub(crate) fn id_of(raw: &str) -> Out<Ulid> {
    raw.parse()
        .map_err(|_| boxed(error(StatusCode::NOT_FOUND, "commerce.unknown")))
}

fn invalid(what: &str) -> CommerceError {
    CommerceError::Invalid(what.into())
}

#[derive(Deserialize)]
struct Act {
    action: String,
}

async fn act(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, a): (_, Act) = admit(&s, req, FULFIL_PERM, false).await?;
        let action = match a.action.as_str() {
            "pay" => Ok(Action::Pay),
            "cancel" => Ok(Action::Cancel),
            _ => Err(invalid("action is pay or cancel")),
        };
        let ev = ("commerce.order.act", id.to_string(), a.action.clone());
        Ok(commit(&s, &who, ev, |t| {
            let to = refuse!(s.shop.act_in(t, id, refuse!(action))?);
            Ok(Ok(json!({ "state": to.as_str() })))
        }))
    })
    .await
}

#[derive(Deserialize)]
struct Step {
    step: String,
    #[serde(default)]
    text: String,
}

async fn fulfil(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, f): (_, Step) = admit(&s, req, FULFIL_PERM, false).await?;
        let d = s.drivers();
        let ev = ("commerce.order.fulfil", id.to_string(), f.step.clone());
        Ok(commit(&s, &who, ev, |t| {
            let detail = match f.step.as_str() {
                "start" => refuse!(s.shop.fulfil_in(t, id, &d, Action::Fulfil, "")?),
                "complete" => refuse!(s.shop.fulfil_in(t, id, &d, Action::Complete, &f.text)?),
                "tracking" => {
                    refuse!(s.shop.set_tracking_in(t, id, &f.text)?);
                    String::new()
                }
                _ => return Ok(Err(invalid("step is start, complete or tracking"))),
            };
            Ok(Ok(json!({ "detail": detail })))
        }))
    })
    .await
}

#[derive(Deserialize)]
struct To {
    to: String,
}

async fn payment(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, b): (_, To) = admit(&s, req, FINANCE_PERM, true).await?;
        let to = parse_pay(&b.to).filter(|p| *p != Pay::Refunded);
        let to = to.ok_or_else(|| invalid("unknown payment status (refunds: /refund)"));
        let ev = ("commerce.order.payment", id.to_string(), b.to.clone());
        Ok(commit(&s, &who, ev, |t| {
            let to = refuse!(to);
            refuse!(s.shop.payment_in(t, id, to)?);
            Ok(Ok(json!({ "pay": to.as_str() })))
        }))
    })
    .await
}

#[derive(Deserialize)]
struct Why {
    reason: String,
}

async fn refund(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, w): (_, Why) = admit(&s, req, FINANCE_PERM, true).await?;
        let reason = w.reason.trim().to_owned();
        let ev = ("commerce.order.refund", id.to_string(), reason.clone());
        Ok(commit(&s, &who, ev, |t| {
            if reason.is_empty() || reason.chars().count() > 200 {
                return Ok(Err(invalid("a reason of 1..=200 characters")));
            }
            refuse!(s.shop.payment_in(t, id, Pay::Refunded)?);
            let to = refuse!(s.shop.act_in(t, id, Action::Refund)?);
            Ok(Ok(json!({ "state": to.as_str(), "pay": "refunded" })))
        }))
    })
    .await
}
