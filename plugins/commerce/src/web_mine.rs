//! The signed-in member's own orders: `GET /me/orders` and `GET /me/orders/{id}`.
//! Anyone else's order is a 404, the same as no order.

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::read::order_in;
use crate::web::{error, failed, js, St};
use crate::web_gate::Out;
use crate::{Order, Totals};

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/me/orders", get(mine))
        .route("/me/orders/{id}", get(one))
        .with_state(s)
}

/// An order with its frozen totals, integer cents only.
pub(crate) fn order_json(o: &Order, t: Option<&Totals>) -> Value {
    let lines: Vec<Value> = o
        .lines()
        .iter()
        .map(|l| json!({ "sku": l.sku, "title": l.title, "unit_cents": l.unit.cents(), "qty": l.qty }))
        .collect();
    let totals = t.map(|t| {
        json!({
            "subtotal_cents": t.subtotal.cents(), "discount_cents": t.discount.cents(),
            "tax_cents": t.tax.cents(), "shipping_cents": t.shipping.cents(),
            "total_cents": t.total.cents(),
        })
    });
    json!({
        "order": o.id().to_string(),
        "state": o.state().as_str(),
        "pay": o.pay().map(lilith_pay::Status::as_str),
        "lines": lines,
        "totals": totals,
    })
}

/// The caller's buyer key, or 401.
fn me(s: &St, req: &Request) -> Out<String> {
    Ok(format!("member:{}", s.caller(req.headers())?.id))
}

async fn mine(State(s): State<St>, req: Request) -> Response {
    let Ok(key) = me(&s, &req) else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let q = "SELECT id FROM commerce_orders WHERE buyer = ?1 AND state <> 'draft'
             ORDER BY created_ms DESC, id DESC LIMIT 50";
    let r = s.shop.store.read(|t| {
        let ids = t.all::<(Ulid,)>(q, [&key])?;
        let mut out = Vec::with_capacity(ids.len());
        for (id,) in ids {
            out.extend(order_in(t, id)?);
        }
        Ok(out)
    });
    match r {
        Ok(os) => {
            let v: Vec<Value> = os
                .iter()
                .map(|o| order_json(o, s.shop.totals(o.id()).ok().as_ref()))
                .collect();
            js(StatusCode::OK, &json!({ "orders": v }))
        }
        Err(e) => failed(&e.into()),
    }
}

async fn one(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    let Ok(key) = me(&s, &req) else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let none = || error(StatusCode::NOT_FOUND, "commerce.unknown");
    let Ok(id) = id.parse::<Ulid>() else {
        return none();
    };
    let q = "SELECT id FROM commerce_orders WHERE id = ?1 AND buyer = ?2";
    let r = s
        .shop
        .store
        .read(|t| match t.opt::<(Ulid,)>(q, (id, &key))? {
            Some(_) => order_in(t, id),
            None => Ok(None),
        });
    match r {
        Ok(Some(o)) => js(
            StatusCode::OK,
            &order_json(&o, s.shop.totals(id).ok().as_ref()),
        ),
        Ok(None) => none(),
        Err(e) => failed(&e.into()),
    }
}
