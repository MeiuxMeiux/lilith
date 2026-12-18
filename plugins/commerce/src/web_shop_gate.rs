//! The gate for public shop writes (cart, coupon, checkout) and the cart's JSON shape.
//!
//! A public write is rate limited by the host's kernel bucket (429 + `Retry-After`),
//! must be `application/json` (a cross-site form cannot send that without a preflight;
//! the guest cookie is also `SameSite=Lax`), and a signed-in caller must send CSRF.

use axum::extract::Request;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use serde_json::{json, Value};

use crate::web::{error, St};
use crate::web_gate::{boxed, Out};
use crate::CartView;

/// Throttle, content type and (for members) CSRF.
pub(crate) fn public_write(s: &St, req: &Request) -> Out<()> {
    if let Err(ms) = s.host.throttle(req) {
        let mut res = error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
        let secs = ms.div_ceil(1000).max(1).to_string();
        if let Ok(v) = HeaderValue::from_str(&secs) {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return Err(boxed(res));
    }
    let ct = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if !ct.is_some_and(|c| c.starts_with("application/json")) {
        return Err(boxed(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response()));
    }
    if s.host.who(req.headers()).is_some_and(|w| !w.csrf_ok) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    Ok(())
}

/// A cart at live prices, integer cents only.
pub(crate) fn cart_json(v: &CartView) -> Value {
    let lines: Vec<Value> = v
        .lines
        .iter()
        .map(|l| {
            json!({
                "variant": l.variant.to_string(),
                "sku": l.sku,
                "title": l.title,
                "unit_cents": l.unit.cents(),
                "qty": l.qty,
                "line_cents": l.line.cents(),
                "sellable": l.sellable,
            })
        })
        .collect();
    json!({
        "id": v.id.to_string(),
        "currency": v.currency,
        "lines": lines,
        "subtotal_cents": v.subtotal.cents(),
    })
}
