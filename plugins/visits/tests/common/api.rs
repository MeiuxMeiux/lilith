//! The seeded Nocturne traffic and an API caller for the route tests.
#![allow(dead_code)]

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use lilith_plugin_visits::counter::step;
use lilith_plugin_visits::uniques::Uniques;
use lilith_plugin_visits::{classify, Visits};
use lilith_sdk::Plugin;
use serde_json::Value;
use tower::ServiceExt;

use super::{browser, Fake, Rig, DAY, NOON};

/// When, path, status, extra headers.
type View = (
    i64,
    &'static str,
    u16,
    &'static [(&'static str, &'static str)],
);

/// Six Nocturne views over two days: home x3 (one from a search), about, a 404, one GPC.
pub fn seed(r: &Rig) {
    let mut u = Uniques::default();
    let views: [View; 6] = [
        (NOON - DAY, "/", 200, &[]),
        (
            NOON - DAY,
            "/about",
            200,
            &[("user-agent", "Mozilla/5.0 (iPhone) Mobile")],
        ),
        (
            NOON,
            "/",
            200,
            &[("referer", "https://search.example/?q=nocturne")],
        ),
        (NOON, "/", 200, &[("accept-language", "pt-BR")]),
        (NOON, "/nope", 404, &[]),
        (NOON, "/", 200, &[("sec-gpc", "1")]),
    ];
    for (at, path, code, extra) in views {
        r.set(at);
        let h = browser(extra);
        let hit = classify(&axum::http::Method::GET, path, &h, code, "text/html").unwrap();
        step(&r.tally, &mut u, &hit).unwrap();
    }
}

pub fn call(r: &Rig, method: &str, uri: &str, cookie: &str) -> (StatusCode, Value) {
    let app = Visits::new(r.tally.clone(), Arc::new(Fake))
        .routes()
        .unwrap();
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookie);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let code = res.status();
        let b = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (code, serde_json::from_slice(&b).unwrap_or(Value::Null))
    })
}
