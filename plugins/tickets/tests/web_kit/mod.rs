//! Kit for the W7-05b route tests: a fake [`Host`] (bot verdict, caller, throttle; parts
//! travel as JSON `[[name, [bytes]]]` under `test/parts`), a temp media store and the
//! plugin router driven through tower oneshot.
#![allow(dead_code)]

use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::http::Response;
use axum::Router;
use lilith_plugin_tickets::web::intake::INTAKE_BODIES;
use lilith_plugin_tickets::web::{Intake, BODY_LIMIT};
use lilith_plugin_tickets::TicketsWeb;
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use serde_json::Value;
use tower::ServiceExt;

use crate::common::{book_on, recorder, store};

mod fake;
pub use fake::Fake;

pub struct Kit {
    pub dir: tempfile::TempDir,
    pub web: TicketsWeb,
    pub app: Router,
}

pub fn kit(name: &str, host: Fake) -> Kit {
    kit_quota(name, host, u64::MAX)
}

/// `kit` over a private decode gate.
pub fn kit_gate(name: &str, host: Fake, gate: lilith_plugin_tickets::web::Gate) -> Kit {
    let k = kit(name, host);
    let web = k.web.with_gate(gate);
    let app = web.routes().unwrap();
    Kit { app, web, ..k }
}

pub fn kit_quota(name: &str, host: Fake, quota: u64) -> Kit {
    let dir = tempfile::tempdir().unwrap();
    let objects = Arc::new(LocalStore::new(dir.path()).unwrap());
    let store = store(name);
    let book = book_on(&store, Some(recorder().0));
    // A private intake budget per kit: parallel tests never share the process one.
    let intake = Intake::new(INTAKE_BODIES * BODY_LIMIT);
    let web = TicketsWeb::new(book, Arc::new(host), objects, quota).with_intake(intake);
    let app = web.routes().unwrap();
    Kit { dir, web, app }
}

/// The text fields of a valid Nocturne report of `kind`.
pub fn form(kind: &str) -> Vec<(String, Vec<u8>)> {
    let f = [
        ("title", "Nocturne queue forgets order"),
        ("body", "Reorder, reload: order is lost."),
        ("kind", kind),
        ("page_url", "https://nocturne.example/queue"),
    ];
    f.iter()
        .map(|(k, v)| (k.to_string(), v.as_bytes().to_vec()))
        .collect()
}

/// `form` with one field replaced (or added).
pub fn with(mut f: Vec<(String, Vec<u8>)>, k: &str, v: &[u8]) -> Vec<(String, Vec<u8>)> {
    f.retain(|(n, _)| n != k || k == "shot");
    f.push((k.to_string(), v.to_vec()));
    f
}

impl Kit {
    pub fn get(&self, path: &str) -> Request<Body> {
        Request::get(path).body(Body::empty()).unwrap()
    }
    pub fn request(&self, parts: &[(String, Vec<u8>)]) -> Request<Body> {
        let body = serde_json::to_vec(parts).unwrap();
        let b = Request::post("/new").header("content-type", "test/parts");
        let b = b.header("content-length", body.len());
        b.header("user-agent", "Nocturne-UA/1.0")
            .body(Body::from(body))
            .unwrap()
    }
    /// The raw answer: status, headers, body text.
    pub async fn text(&self, req: Request<Body>) -> (u16, axum::http::HeaderMap, String) {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (head, body) = res.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        (
            head.status.as_u16(),
            head.headers,
            String::from_utf8(bytes.to_vec()).unwrap(),
        )
    }
    pub async fn send(&self, req: Request<Body>) -> (u16, axum::http::HeaderMap, Value) {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (head, body) = res.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (head.status.as_u16(), head.headers, v)
    }
    pub async fn post(&self, parts: &[(String, Vec<u8>)], _: bool) -> (u16, Value) {
        let (c, _, v) = self.send(self.request(parts)).await;
        (c, v)
    }
    /// `post` on its own task (concurrency tests): the status code.
    pub fn post_task(&self, parts: Vec<(String, Vec<u8>)>) -> tokio::task::JoinHandle<u16> {
        let (app, req) = (self.app.clone(), self.request(&parts));
        tokio::spawn(async move { app.oneshot(req).await.unwrap().status().as_u16() })
    }
    pub async fn raw(&self, body: Vec<u8>) -> (u16, Value) {
        let req = Request::post("/new").header("content-type", "test/parts");
        let (c, _, v) = self.send(req.body(Body::from(body)).unwrap()).await;
        (c, v)
    }
}
