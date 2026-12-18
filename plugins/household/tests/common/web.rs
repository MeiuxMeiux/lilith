//! A fake host and a request helper for the route tests (Nocturne fixtures).

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use lilith_plugin_household::Host;
use serde_json::Value;
use tower::ServiceExt;

/// Users by `x-test-user`. "admin" holds everything; "staff" view; "nurse" view +
/// medical; "ghost" nothing; anyone else is a guardian (household.own).
pub struct Fake;

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-test-user")?.to_str().ok().map(String::from)
    }
    fn can(&self, m: &str, perm: &str) -> bool {
        match m {
            "admin" => true,
            "staff" => perm == "household.view",
            "nurse" => perm == "household.view" || perm == "household.medical.view",
            "ghost" => false,
            _ => perm == "household.own",
        }
    }
    fn name(&self, m: &str) -> Option<String> {
        Some(format!("{m} Nocturne"))
    }
}

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDRnocturne";

/// One request; `body` starting with the PNG magic goes as raw bytes, else as JSON.
pub async fn call(
    app: &axum::Router,
    m: &str,
    uri: &str,
    user: &str,
    body: &[u8],
) -> (StatusCode, Value) {
    let ct = if body.starts_with(b"\x89PNG") {
        "image/png"
    } else {
        "application/json"
    };
    let mut req = Request::builder()
        .method(m)
        .uri(uri)
        .header("content-type", ct);
    if !user.is_empty() {
        req = req.header("x-test-user", user);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_vec())).unwrap())
        .await
        .unwrap();
    let code = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}
