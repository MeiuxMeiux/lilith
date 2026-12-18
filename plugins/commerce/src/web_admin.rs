//! Staff catalog routes behind `commerce.catalog` (read live) and CSRF: products,
//! variants and stock moves. Each change and its audit row commit in one transaction.
//!
//! - `POST /admin/products` {slug, title, category, tax_group, active}
//! - `POST /admin/products/{id}` {title, category, tax_group, active} (a new revision)
//! - `POST /admin/products/{id}/variants` {sku, options, price_cents, active}
//! - `POST /admin/variants/{id}` {options, price_cents, active} (a new revision)
//! - `POST /admin/variants/{id}/stock` {receive | adjust, reason}

use axum::extract::{Path, Request, State};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use lilith_store::Ulid;
use serde_json::json;

use crate::error::refuse;
use crate::web::St;
use crate::web_admin_body::{Prod, Stock, Var};
use crate::web_gate::{admit, commit};
use crate::web_host::CATALOG_PERM;
use crate::web_orders::{id_of, run};
use crate::CommerceError;

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/admin/products", post(add_product))
        .route("/admin/products/{id}", post(edit_product))
        .route("/admin/products/{id}/variants", post(add_variant))
        .route("/admin/variants/{id}", post(edit_variant))
        .route("/admin/variants/{id}/stock", post(stock))
        .with_state(s)
}

async fn add_product(State(s): State<St>, req: Request) -> Response {
    run(async {
        let (who, p): (_, Prod) = admit(&s, req, CATALOG_PERM, false).await?;
        let ev = ("commerce.product.add", p.slug.clone(), p.title.clone());
        Ok(commit(&s, &who, ev, |t| {
            let id = refuse!(s.shop.add_product_in(t, &p.slug, &p.rev())?);
            Ok(Ok(json!({ "id": id.to_string() })))
        }))
    })
    .await
}

async fn edit_product(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, p): (_, Prod) = admit(&s, req, CATALOG_PERM, false).await?;
        let ev = ("commerce.product.edit", id.to_string(), p.title.clone());
        Ok(commit(&s, &who, ev, |t| {
            let rev = refuse!(s.shop.edit_product_in(t, id, &p.rev())?);
            Ok(Ok(json!({ "rev": rev })))
        }))
    })
    .await
}

async fn add_variant(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, v): (_, Var) = admit(&s, req, CATALOG_PERM, false).await?;
        let data = format!("{} {}", v.sku, v.price_cents);
        let ev = ("commerce.variant.add", id.to_string(), data);
        Ok(commit(&s, &who, ev, |t| {
            let vid = refuse!(s.shop.add_variant_in(t, id, &v.sku, &v.rev())?);
            Ok(Ok(json!({ "id": vid.to_string() })))
        }))
    })
    .await
}

async fn edit_variant(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id = id_of(&id)?;
        let (who, v): (_, Var) = admit(&s, req, CATALOG_PERM, false).await?;
        let data = format!("price {} active {}", v.price_cents, v.active);
        let ev = ("commerce.variant.edit", id.to_string(), data);
        Ok(commit(&s, &who, ev, |t| {
            let rev = refuse!(s.shop.edit_variant_in(t, id, &v.rev())?);
            Ok(Ok(json!({ "rev": rev })))
        }))
    })
    .await
}

async fn stock(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    run(async {
        let id: Ulid = id_of(&id)?;
        let (who, m): (_, Stock) = admit(&s, req, CATALOG_PERM, false).await?;
        let data = format!("{:?} {:?} {}", m.receive, m.adjust, m.reason);
        let ev = ("commerce.stock", id.to_string(), data);
        Ok(commit(&s, &who, ev, |t| {
            match (m.receive, m.adjust) {
                (Some(n), None) => refuse!(s.shop.receive_in(t, id, n, &m.reason)?),
                (None, Some(d)) => refuse!(s.shop.adjust_in(t, id, d, &m.reason)?),
                _ => {
                    let e = CommerceError::Invalid("receive or adjust".into());
                    return Ok(Err(e));
                }
            }
            Ok(Ok(json!({})))
        }))
    })
    .await
}
