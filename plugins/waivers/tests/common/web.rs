//! A fake host and a request helper for the route tests (Nocturne fixtures).

use axum::body::Body;
use axum::http::{Extensions, HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use lilith_plugin_waivers::{Dependent, Host};
use serde_json::Value;
use tower::ServiceExt;

/// Users by `x-test-user` (step-up fresh unless `x-test-stale`); "admin" holds manage, "staff" verify; a guardian signs for
/// dependents named `<user>:<child>`.
pub struct Fake;

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-test-user")?.to_str().ok().map(String::from)
    }
    fn can(&self, m: &str, perm: &str) -> bool {
        (m == "admin" && perm == "waivers.manage") || (m == "staff" && perm == "waivers.verify")
    }
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        head.get("x-test-stale").is_none()
    }
    fn may_sign(&self, m: &str, dep: &str) -> bool {
        dep.starts_with(&format!("{m}:"))
    }
    fn dependents(&self, m: &str) -> Vec<Dependent> {
        vec![Dependent {
            id: format!("{m}:wren"),
            name: "Wren".into(),
        }]
    }
    fn ip(&self, _: &HeaderMap, _: &Extensions) -> String {
        "198.51.100.4".into()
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
    // "admin+stale": signed in as admin without a fresh step-up.
    if let Some(u) = user.strip_suffix("+stale") {
        req = req.header("x-test-user", u).header("x-test-stale", "1");
    } else if !user.is_empty() {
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
