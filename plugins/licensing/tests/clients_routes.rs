//! Y16-01 routes: live RBAC before the body (member 403, signed-out 401), view vs manage,
//! CRUD over HTTP, and no client name on the public routes (`/ping`, `/lease`).

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{HeaderMap, Request, StatusCode};
use licensing::routes::{self, Host};
use serde_json::{json, Value};
use tower::ServiceExt;

use super::clients::{svc, NAME};
use crate::common::Fx;

/// `x-who: <role>`; admin holds every perm, support views only, member none.
struct Roles;
impl Host for Roles {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-who")?.to_str().ok().map(str::to_string)
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        match member {
            "admin" => true,
            "support" => perm.ends_with(".view"),
            _ => false,
        }
    }
    fn stepped_up(&self, _: &HeaderMap) -> bool {
        false
    }
}

async fn call(
    app: &axum::Router,
    who: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if !who.is_empty() {
        req = req.header("x-who", who);
    }
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let code = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn app(fx: &Fx) -> axum::Router {
    let (keys, _, _) = svc(fx);
    let api = routes::router(keys, Arc::new(Roles));
    let p = licensing::Licensing;
    lilith_sdk::Plugin::routes(&p).unwrap().merge(api)
}

#[tokio::test]
async fn gate_runs_before_the_body() {
    let fx = Fx::new();
    let app = app(&fx);
    let junk = json!({"nope": 1});
    let (code, _) = call(&app, "", "GET", "/admin/clients", Value::Null).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    let (code, v) = call(&app, "member", "POST", "/admin/clients", junk.clone()).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("forbidden"))
    );
    let (code, _) = call(&app, "member", "GET", "/admin/clients", Value::Null).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = call(&app, "support", "POST", "/admin/clients", junk.clone()).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "support views, never writes");
    let (code, _) = call(&app, "admin", "POST", "/admin/clients", junk).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn crud_over_http_and_no_name_on_public_routes() {
    let fx = Fx::new();
    let app = app(&fx);
    let form = json!({"name": NAME, "plan": "studio", "skin": "nocturne"});
    let (code, v) = call(&app, "admin", "POST", "/admin/clients", form).await;
    assert_eq!(code, StatusCode::OK, "{v}");
    let id = v["client_id"].as_str().unwrap().to_string();
    let edit = json!({"name": NAME, "plan": "agency", "channel": "beta"});
    let uri = format!("/admin/clients/{id}");
    let (code, _) = call(&app, "admin", "POST", &uri, edit).await;
    assert_eq!(code, StatusCode::OK);
    let (code, v) = call(&app, "support", "GET", &uri, Value::Null).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(v["client"]["channel"], "beta");
    assert_eq!(
        v["activity"][0]["changed"],
        json!(["plan", "skin", "channel"])
    );
    let (_, v) = call(&app, "support", "GET", "/admin/clients", Value::Null).await;
    assert_eq!(v["clients"][0]["name"], NAME);
    assert_eq!(v["channels"], json!(["stable", "beta"]));
    let (code, _) = call(&app, "admin", "GET", "/admin/clients/cl_nope", Value::Null).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let bad = json!({"name": NAME, "plan": "studio", "licence": "00ff00ff00ff00ff"});
    let (code, v) = call(&app, "admin", "POST", &uri, bad).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("unknown_licence"))
    );
    for (method, path) in [("GET", "/ping"), ("POST", "/lease")] {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let text = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        assert!(!String::from_utf8_lossy(&text).contains(NAME), "{path}");
    }
}
