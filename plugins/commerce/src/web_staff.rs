//! Staff reads for the admin spaces (W5-04a); changes go through [`crate::web_orders`].
//! Session 401, permission read live else 403, no CSRF on reads, integer cents only.
//! `GET /admin/orders?state=` (newest first, max 100, no drafts) and `GET
//! /admin/orders/{id}` (+ events): fulfil or finance. `GET /admin/finance`: finance.

use axum::extract::{Path, State as Ax};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::Panel;
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::read::order_in;
use crate::web::{error, failed, js, St};
use crate::web_gate::{boxed, Out};
use crate::web_host::{FINANCE_PERM, FULFIL_PERM};
use crate::web_mine::order_json;
use crate::web_orders::{id_of, run};
use crate::State;

/// Most rows one list returns.
pub const MAX_ROWS: i64 = 100;

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/admin/orders", get(list))
        .route("/admin/orders/{id}", get(one))
        .route("/admin/finance", get(finance))
        .with_state(s)
}

/// The admin panels, one per `[[nav]]` entry of the manifest (same ids and labels).
pub(crate) fn panels() -> Vec<Panel> {
    [
        ("counter", "Orders"),
        ("catalog", "Catalog and stock"),
        ("fulfilment", "Fulfilment queue"),
        ("finance", "Payments and refunds"),
    ]
    .map(|(id, t)| Panel {
        id: id.into(),
        title: t.into(),
    })
    .into()
}

/// Session, then any one of `perms` held right now.
fn staff(s: &St, head: &HeaderMap, perms: &[&str]) -> Out<()> {
    let who = s.caller(head)?;
    match perms.iter().any(|p| s.host.can(&who.id, p)) {
        true => Ok(()),
        false => Err(boxed(StatusCode::FORBIDDEN.into_response())),
    }
}

/// An order row for staff: the member view plus when it was created.
fn row(s: &St, id: Ulid, created_ms: i64) -> Out<Value> {
    let o = s.shop.store.read(|t| order_in(t, id));
    let o = o.map_err(|e| boxed(failed(&e.into())))?;
    let Some(o) = o else {
        return Err(boxed(error(StatusCode::NOT_FOUND, "commerce.unknown")));
    };
    let mut v = order_json(&o, s.shop.totals(id).ok().as_ref());
    v["created_ms"] = json!(created_ms);
    Ok(v)
}

fn rows(s: &St, q: &str, arg: &str) -> Out<Vec<Value>> {
    let ids = s
        .shop
        .store
        .read(|t| t.all::<(Ulid, i64)>(q, (arg, MAX_ROWS)));
    let ids = ids.map_err(|e| boxed(failed(&e.into())))?;
    ids.into_iter().map(|(id, at)| row(s, id, at)).collect()
}

/// `state=<state>` from the query, `""` for every state; an unknown state is a 422.
fn state_of(uri: &Uri) -> Out<String> {
    const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;
    let q = uri.query().unwrap_or("");
    let raw = q.split('&').find_map(|kv| kv.strip_prefix("state="));
    match raw {
        None | Some("") => Ok(String::new()),
        Some(v) if State::parse(v).is_some_and(|s| s != State::Draft) => Ok(v.into()),
        Some(_) => Err(boxed(error(BAD, "commerce.invalid"))),
    }
}

async fn list(Ax(s): Ax<St>, head: HeaderMap, uri: Uri) -> Response {
    run(async {
        staff(&s, &head, &[FULFIL_PERM, FINANCE_PERM])?;
        let state = state_of(&uri)?;
        let q = "SELECT id, created_ms FROM commerce_orders
                 WHERE state <> 'draft' AND (?1 = '' OR state = ?1)
                 ORDER BY created_ms DESC, id DESC LIMIT ?2";
        let v = rows(&s, q, &state)?;
        Ok(js(StatusCode::OK, &json!({ "orders": v })))
    })
    .await
}

async fn one(Ax(s): Ax<St>, Path(id): Path<String>, head: HeaderMap) -> Response {
    run(async {
        staff(&s, &head, &[FULFIL_PERM, FINANCE_PERM])?;
        let id = id_of(&id)?;
        let q = "SELECT created_ms FROM commerce_orders WHERE id = ?1 AND state <> 'draft'";
        let at = s.shop.store.read(|t| t.opt::<(i64,)>(q, [id]));
        let at = at.map_err(|e| boxed(failed(&e.into())))?;
        let Some((at,)) = at else {
            return Ok(error(StatusCode::NOT_FOUND, "commerce.unknown"));
        };
        let mut v = row(&s, id, at)?;
        let ev = s.shop.events(id).map_err(|e| boxed(failed(&e)))?;
        let ev: Vec<Value> = ev
            .iter()
            .map(|e| json!({ "field": e.field, "from": e.from, "to": e.to, "at_ms": e.at_ms }))
            .collect();
        v["events"] = json!(ev);
        Ok(js(StatusCode::OK, &v))
    })
    .await
}

async fn finance(Ax(s): Ax<St>, head: HeaderMap) -> Response {
    run(async {
        staff(&s, &head, &[FINANCE_PERM])?;
        let q = "SELECT id, created_ms FROM commerce_orders
                 WHERE pay_status IS NOT NULL AND ?1 = ''
                 ORDER BY created_ms DESC, id DESC LIMIT ?2";
        let payments = rows(&s, q, "")?;
        let q = "SELECT order_id, at_ms FROM commerce_order_events
                 WHERE field = 'payment' AND to_v = 'refunded'
                 ORDER BY seq DESC LIMIT ?1";
        let r = s.shop.store.read(|t| t.all::<(Ulid, i64)>(q, [MAX_ROWS]));
        let r = r.map_err(|e| boxed(failed(&e.into())))?;
        let refunds: Vec<Value> = r
            .into_iter()
            .map(|(id, at)| {
                let total = s.shop.totals(id).map(|t| t.total.cents()).ok();
                json!({ "order": id.to_string(), "at_ms": at, "total_cents": total })
            })
            .collect();
        let v = json!({ "payments": payments, "refunds": refunds });
        Ok(js(StatusCode::OK, &v))
    })
    .await
}
