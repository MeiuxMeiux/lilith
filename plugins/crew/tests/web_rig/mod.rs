//! CREW-COV-1 route rig: a fake host (`x-who` header = session, grants as
//! `<id> <perm>` pairs) and a one-shot caller that checks `no-store` on every answer.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use http_body_util::BodyExt;
use lilith_plugin_crew::{CrewPlugin, Host};
use lilith_sdk::Plugin;
use serde_json::Value;
use tower::ServiceExt;

use crate::common;

/// `x-who: <id>` is the session; `grants` holds `<id> <perm>` pairs.
pub struct Fake(BTreeSet<String>);

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-who")?.to_str().ok().map(String::from)
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        self.0.contains(&format!("{member} {perm}"))
    }
}

pub struct App(pub axum::Router, pub common::Rig);

impl App {
    pub fn new() -> Self {
        let g = common::rig();
        let grants = ["boss crew.view", "boss crew.manage", "eye crew.view"];
        let host = Fake(grants.iter().map(|s| s.to_string()).collect());
        let p = CrewPlugin::new(g.r.clone(), Arc::new(host));
        Self(p.routes().unwrap(), g)
    }
    pub async fn call(&self, m: &str, path: &str, who: Option<&str>, body: Value) -> (u16, Value) {
        let mut b = Request::builder().method(m).uri(path);
        if let Some(w) = who {
            b = b.header("x-who", w);
        }
        let req = b.header("content-type", "application/json");
        let res = self
            .0
            .clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap());
        let res = res.await.unwrap();
        let cc = res
            .headers()
            .get("cache-control")
            .map(|v| v.to_str().unwrap().to_owned());
        assert_eq!(cc.as_deref(), Some("no-store"), "{m} {path}");
        let code = res.status().as_u16();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }
}
