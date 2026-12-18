//! Request building and sending for the route rig.

use axum::body::Body;
use axum::extract::Request;
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// One request: `method url` as `who` (CSRF header when `csrf`), JSON body if any.
pub fn req(
    method: &str,
    url: &str,
    who: Option<&str>,
    csrf: bool,
    body: Option<&Value>,
) -> Request {
    let mut b = Request::builder().method(method).uri(url);
    if let Some(w) = who {
        b = b.header("x-member", w);
    }
    if csrf {
        b = b.header("x-csrf", "1");
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    let body = body.map_or(Body::empty(), |v| Body::from(v.to_string()));
    b.body(body).unwrap()
}

/// Send `r` through `app` -> (status, JSON or null).
pub async fn send(app: &Router, r: Request) -> (u16, Value) {
    let res = app.clone().oneshot(r).await.unwrap();
    let code = res.status().as_u16();
    if code < 300 {
        assert_eq!(res.headers().get("cache-control").unwrap(), "no-store");
    }
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}
