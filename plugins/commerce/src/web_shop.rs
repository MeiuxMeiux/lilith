//! Public cart routes for the signed-in member or the guest cookie: `GET /cart`, `POST
//! /cart` (add or set a line) and `POST /cart/coupon` (a preview; unknown, expired or
//! used-up codes all get the one neutral `commerce.coupon.invalid`).

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_pay::Money;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::coupon::redeemable;
use crate::totals::{compute, Priced};
use crate::web::{error, failed, js, St};
use crate::web_gate::{body, boxed, cart_cookie, owner, Out};
use crate::web_shop_gate::{cart_json, public_write};
use crate::{CartView, CommerceError, Owner};

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/catalog", get(crate::web_catalog::catalog))
        .route("/cart", get(cart).post(put))
        .route("/cart/coupon", post(coupon))
        .with_state(s)
}

/// Open (or find) the owner's cart.
fn open(s: &St, o: &Owner) -> Out<Ulid> {
    let cur =
        lilith_pay::Currency::parse(&s.live().currency).map_err(|e| boxed(failed(&e.into())))?;
    s.shop.cart_open(o, cur).map_err(|e| boxed(failed(&e)))
}

async fn cart(State(s): State<St>, req: Request) -> Response {
    let Ok((o, _)) = owner(&s, req.headers(), false) else {
        return js(StatusCode::OK, &json!({ "lines": [], "subtotal_cents": 0 }));
    };
    let view = open(&s, &o).and_then(|id| s.shop.cart(id, &o).map_err(|e| boxed(failed(&e))));
    match view {
        Ok(v) => js(StatusCode::OK, &cart_json(&v)),
        Err(r) => *r,
    }
}

#[derive(Deserialize)]
struct Put {
    variant: String,
    qty: u32,
    #[serde(default)]
    set: bool,
}

async fn put(State(s): State<St>, req: Request) -> Response {
    let r = async {
        public_write(&s, &req)?;
        let (o, minted) = owner(&s, req.headers(), true)?;
        let p: Put = body(req).await?;
        if p.qty > s.live().max_qty {
            return Err(boxed(error(
                StatusCode::UNPROCESSABLE_ENTITY,
                "commerce.qty",
            )));
        }
        let var = crate::web_orders::id_of(&p.variant)?;
        let id = open(&s, &o)?;
        let v = match p.set {
            true => s.shop.cart_set(id, &o, var, p.qty),
            false => s.shop.cart_add(id, &o, var, p.qty),
        };
        Ok((v.map_err(|e| boxed(failed(&e)))?, minted))
    };
    match r.await {
        Ok((v, minted)) => with_cookie(js(StatusCode::OK, &cart_json(&v)), minted),
        Err(r) => *r,
    }
}

fn with_cookie(mut res: Response, minted: Option<String>) -> Response {
    if let Some(Ok(c)) = minted.map(|t| HeaderValue::from_str(&cart_cookie(&t))) {
        res.headers_mut().insert(header::SET_COOKIE, c);
    }
    res
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

async fn coupon(State(s): State<St>, req: Request) -> Response {
    let r = async {
        public_write(&s, &req)?;
        let (o, _) = owner(&s, req.headers(), false)?;
        let c: Code = body(req).await?;
        let v: CartView =
            open(&s, &o).and_then(|id| s.shop.cart(id, &o).map_err(|e| boxed(failed(&e))))?;
        let key = o.key().map_err(|e| boxed(failed(&e)))?;
        let now = s.shop.now().map_err(|e| boxed(failed(&e)))?;
        let sub = v.subtotal.cents();
        let found = s
            .shop
            .store
            .read(|t| redeemable(t, &c.code, &key, sub, now));
        let found: Result<_, CommerceError> = found.map_err(CommerceError::from).and_then(|r| r);
        let (_, kind) = found.map_err(|e| boxed(failed(&e)))?;
        let lines: Vec<Priced> = v
            .lines
            .iter()
            .map(|l| Priced {
                unit: l.unit,
                qty: l.qty,
                rate_bps: 0,
            })
            .collect();
        let t = compute(&lines, Some(kind), Money(0)).map_err(|e| boxed(failed(&e)))?;
        Out::Ok(json!({ "ok": true, "discount_cents": t.discount.cents(), "subtotal_cents": sub }))
    };
    match r.await {
        Ok(v) => js(StatusCode::OK, &v),
        Err(r) => *r,
    }
}
