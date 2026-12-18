//! A stand-in host for the routes: `x-who: <member>`, `x-perms: a,b`, `x-step: 1` play
//! the host's live checks (`who` notes the perms header for the `can` that follows on
//! the same thread), plus a one-shot caller that answers (status, body).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use lilith_plugin_coin::routes::{router, Host};
use lilith_sdk::caps::EgressPort;
use tower::ServiceExt;

pub struct Fake(pub &'static dyn EgressPort);
thread_local!(static PERMS: std::cell::RefCell<String> = Default::default());
fn h<'a>(head: &'a HeaderMap, k: &str) -> &'a str {
    head.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        PERMS.with(|p| *p.borrow_mut() = h(head, "x-perms").to_string());
        Some(h(head, "x-who").to_string()).filter(|w| !w.is_empty())
    }
    fn can(&self, _: &str, perm: &str) -> bool {
        PERMS.with(|p| p.borrow().split(',').any(|x| x == perm))
    }
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        h(head, "x-step") == "1"
    }
    fn egress(&self) -> &dyn EgressPort {
        self.0
    }
}

/// The coin router over `svc` with the fake host (`egress` is leaked for 'static).
pub fn app(svc: lilith_plugin_coin::Coins, egress: super::SecretEgress<'static>) -> axum::Router {
    let egress: &'static dyn EgressPort = Box::leak(Box::new(egress));
    router(svc, Arc::new(Fake(egress)))
}

/// GET when `body` is empty, else POST.
pub async fn call(
    app: &axum::Router,
    uri: &str,
    hdr: &[(&str, &str)],
    body: &str,
) -> (StatusCode, String) {
    let method = if body.is_empty() { "GET" } else { "POST" };
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in hdr {
        req = req.header(*k, *v);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let code = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, String::from_utf8_lossy(&bytes).into_owned())
}
