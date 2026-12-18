//! `GET /catalog`: sellable products with their active variants only, integer cents,
//! a content ETag and 304 on `If-None-Match`.

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::view::product_view;
use crate::web::{failed, js, St};
use crate::CommerceError;

pub(crate) async fn catalog(State(s): State<St>, req: Request) -> Response {
    let q = "SELECT id FROM commerce_products ORDER BY created_ms, id";
    let r = s.shop.store.read(|t| {
        let mut out = Vec::new();
        for (id,) in t.all::<(Ulid,)>(q, [])? {
            match product_view(t, id)? {
                Some(p) if p.sellable() => out.push(p),
                _ => {}
            }
        }
        Ok(out)
    });
    let Ok(products) = r else {
        return failed(&CommerceError::Invalid("catalog".into()));
    };
    let items: Vec<Value> = products
        .iter()
        .map(|p| {
            let vs: Vec<Value> = p
                .variants
                .iter()
                .filter(|v| v.active)
                .map(|v| {
                    json!({ "id": v.id.to_string(), "sku": v.sku, "options": v.options,
                    "price_cents": v.price.cents() })
                })
                .collect();
            json!({ "id": p.id.to_string(), "slug": p.slug, "title": p.title,
                "category": p.category, "variants": vs })
        })
        .collect();
    let v = json!({ "currency": s.live().currency, "products": items });
    let tag = format!("\"c-{}\"", &crate::atomic::hash(&v.to_string())[..16]);
    let seen = req
        .headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|h| h.to_str().ok());
    let mut res = if seen == Some(tag.as_str()) {
        let mut r = js(StatusCode::NOT_MODIFIED, &json!({}));
        *r.body_mut() = axum::body::Body::empty();
        r
    } else {
        js(StatusCode::OK, &v)
    };
    let h = res.headers_mut();
    let cache = HeaderValue::from_static("public, max-age=60, must-revalidate");
    h.insert(header::CACHE_CONTROL, cache);
    if let Ok(t) = HeaderValue::from_str(&tag) {
        h.insert(header::ETAG, t);
    }
    res
}
