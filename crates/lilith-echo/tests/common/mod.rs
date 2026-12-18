//! Shared route rig: the plugin router over an in-memory store, a fake Gate and a
//! hand-advanced clock.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use http_body_util::BodyExt;
use lilith_echo::embed::ancestors;
use lilith_echo::{Caller, Cards, Echo, EchoPlugin, Gate, Shares};
use lilith_kernel::http::FrameAncestors;
use lilith_sdk::Plugin;
use lilith_store::Store;
use tower::ServiceExt;

/// `x-user` names the caller; `x-csrf: ok` passes csrf; "editor" and "writer" hold
/// echo.share; "admin" holds echo.share and echo.share.manage.
struct Fake;
impl Gate for Fake {
    fn who(&self, h: &HeaderMap) -> Option<Caller> {
        let id = h.get("x-user")?.to_str().ok()?.to_string();
        Some(Caller {
            id,
            csrf_ok: h.get("x-csrf").is_some_and(|v| v == "ok"),
        })
    }
    fn can(&self, user: &str, perm: &str) -> bool {
        match user {
            "admin" => perm == "echo.share" || perm == "echo.share.manage",
            "editor" | "writer" => perm == "echo.share",
            _ => false,
        }
    }
}

pub fn app() -> (axum::Router, Arc<Cards>, Arc<AtomicI64>) {
    let store = Store::memory("echo-routes").unwrap();
    let sql = EchoPlugin::default().migrations()[0].sql;
    let body: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    store
        .write(|c| {
            body.split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .try_for_each(|s| c.execute(s, []).map(|_| ()))
        })
        .unwrap();
    let clock = Arc::new(AtomicI64::new(1_700_000_000_000));
    let c = clock.clone();
    let cards = Arc::new(Cards::default());
    let echo = Echo {
        cards: cards.clone(),
        shares: Shares::new(store, Arc::new(move || c.load(Ordering::SeqCst))),
        gate: Arc::new(Fake),
        origin: "https://nocturne.example".into(),
        frame: ancestors(&["'self'", "https://partner.example"]),
    };
    (EchoPlugin::new(echo).routes().unwrap(), cards, clock)
}

pub async fn call(
    app: &axum::Router,
    req: Request<Body>,
) -> (u16, HeaderMap, Vec<u8>, Option<FrameAncestors>) {
    let res = app.clone().oneshot(req).await.unwrap();
    let fa = res.extensions().get::<FrameAncestors>().cloned();
    let (code, head) = (res.status().as_u16(), res.headers().clone());
    (
        code,
        head,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
        fa,
    )
}

pub fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

pub fn as_(method: &str, uri: &str, user: &str, csrf: bool, body: &str) -> Request<Body> {
    let mut r = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-user", user);
    if csrf {
        r = r.header("x-csrf", "ok");
    }
    r.body(Body::from(body.to_string())).unwrap()
}

/// A header as text ("" when absent).
pub fn hv<'a>(h: &'a HeaderMap, k: &str) -> &'a str {
    h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
