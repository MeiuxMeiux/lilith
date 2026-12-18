//! A fake host and a request helper for the route tests (Nocturne fixtures).

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use lilith_plugin_runs::Host;
use serde_json::Value;
use tower::ServiceExt;

/// Users by `x-test-user`. "admin" holds everything ("owner" too, and has passed a fresh
/// passkey step-up); "ghost" and "rex" (crew whose role
/// was taken away) nothing; anyone else is a guardian (runs.book) and may use the day-of
/// panel (runs.day.view), owning dependents named `<user>-kid<n>`.
pub struct Fake;

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-test-user")?.to_str().ok().map(String::from)
    }
    fn can(&self, m: &str, perm: &str) -> bool {
        match m {
            "admin" | "owner" => true,
            "ghost" | "rex" => false,
            _ => perm == "runs.book" || perm == "runs.day.view",
        }
    }
    fn owns(&self, g: &str, dep: &str) -> bool {
        dep.starts_with(&format!("{g}-kid"))
    }
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        self.who(head).as_deref() == Some("owner")
    }
}

pub async fn call(
    app: &axum::Router,
    m: &str,
    uri: &str,
    user: &str,
    body: &str,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(m)
        .uri(uri)
        .header("content-type", "application/json");
    if !user.is_empty() {
        req = req.header("x-test-user", user);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let code = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}
