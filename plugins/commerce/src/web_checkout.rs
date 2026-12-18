//! Checkout and the member's own orders. `GET /checkout/form` hands out the bot check's
//! hidden fields; `POST /checkout` (public write gate + bot check) turns the caller's
//! cart into a placed order with frozen totals and a contact `email` (required for
//! guests; members default to their profile email). Payment stays `pending` until staff
//! (or the recorded test driver) move it: there is no live provider and no egress here.

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_pay::{rules, Currency};
use serde_json::{json, Value};

use crate::order_email::clean_email;
use crate::web::{error, failed, js, St};
use crate::web_gate::{boxed, owner, Out, MAX_BODY};
use crate::web_host::Bot;
use crate::web_mine::order_json;
use crate::web_shop_gate::public_write;
use crate::Checkout;

/// The bot check's own fields (time token, nonce, honeypot).
const BOT_FIELDS: [&str; 3] = ["_t", "_n", "website"];

pub(crate) fn router(s: St) -> Router {
    Router::new()
        .route("/checkout/form", get(form))
        .route("/checkout", post(checkout))
        .with_state(s)
}

async fn form(State(s): State<St>) -> Response {
    let f: serde_json::Map<String, Value> = s
        .host
        .form()
        .into_iter()
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    js(StatusCode::OK, &json!({ "fields": f }))
}

async fn checkout(State(s): State<St>, req: Request) -> Response {
    match place(&s, req).await {
        Ok(v) => js(StatusCode::OK, &v),
        Err(r) => *r,
    }
}

async fn place(s: &St, req: Request) -> Out<Value> {
    public_write(s, &req)?;
    let (o, _) = owner(s, req.headers(), false)?;
    let (parts, b) = req.into_parts();
    let Ok(raw) = to_bytes(b, MAX_BODY).await else {
        return Err(boxed(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")));
    };
    let bad = || boxed(error(StatusCode::BAD_REQUEST, "commerce.bad_body"));
    let v: Value = serde_json::from_slice(&raw).map_err(|_| bad())?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let fields: Vec<(String, String)> = BOT_FIELDS
        .iter()
        .map(|k| ((*k).to_owned(), text(k).unwrap_or_default()))
        .collect();
    match s.host.bot(&parts, &fields) {
        Bot::Pass => {}
        Bot::Refuse => return Err(boxed(error(StatusCode::FORBIDDEN, "commerce.refused"))),
        Bot::Limited(_) => return Err(boxed(error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"))),
    }
    let region = text("region").ok_or_else(bad)?;
    let driver = text("driver").unwrap_or_else(|| "pickup".into());
    let coupon = text("coupon").filter(|c| !c.trim().is_empty());
    let email = contact(s, v.get("email"), &o)?;
    let buyer = rules::Buyer {
        id: match &o {
            crate::Owner::Member(id) => Some(id.clone()),
            crate::Owner::Guest(_) => None,
        },
        region,
        ..rules::Buyer::default()
    };
    let (r, h) = (rules::Rules::default(), rules::History::default());
    let c = Checkout {
        coupon: coupon.as_deref(),
        driver: &driver,
        rules: &r,
        buyer: &buyer,
        history: &h,
    };
    let fail = |e: crate::CommerceError| boxed(failed(&e));
    let cur = Currency::parse(&s.live().currency).map_err(|e| fail(e.into()))?;
    let cart = s.shop.cart_open(&o, cur).map_err(fail)?;
    let p = s
        .shop
        .checkout_with(cart, &o, &c, email.as_deref(), &s.drivers())
        .map_err(fail)?;
    let order = s.shop.order(p.order).map_err(fail)?;
    Ok(order_json(&order, Some(&p.totals)))
}

/// The posted contact email, cleaned. Blank or absent falls back to a member's profile
/// email (frozen in the checkout tx); with neither, `email.required`. A malformed one is
/// `email.invalid`. Neither 422 echoes the input. (A profile email cleared between this
/// read and the tx leaves the order without one, as for orders before W5-04c.)
fn contact(s: &St, v: Option<&Value>, o: &crate::Owner) -> Out<Option<String>> {
    let no = |code| boxed(error(StatusCode::UNPROCESSABLE_ENTITY, code));
    let given = match v {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) if t.trim().is_empty() => None,
        Some(Value::String(t)) => Some(clean_email(t).ok_or_else(|| no("email.invalid"))?),
        Some(_) => return Err(no("email.invalid")),
    };
    let fallback = match (&given, o) {
        (Some(_), _) | (None, crate::Owner::Guest(_)) => None,
        (None, crate::Owner::Member(id)) => {
            s.shop.profile_email(id).map_err(|e| boxed(failed(&e)))?
        }
    };
    match (given, fallback) {
        (None, None) => Err(no("email.required")),
        (g, _) => Ok(g),
    }
}
