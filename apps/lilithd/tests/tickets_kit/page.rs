//! W7-05g helpers for tests/tickets_page.rs (included there by `#[path]`, so the other
//! tickets binaries do not compile it): browser GET/POST, hidden-field read, CSP check.

use axum::body::Body;
use axum::http::{HeaderMap, Request};

use crate::rig::{Rig, Who};
use crate::tickets_kit::multipart;

const HTML: &str = "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8";

pub async fn nav(r: &Rig, url: &str, who: Option<&Who>) -> (u16, HeaderMap, String) {
    let mut b = Request::get(url).header("accept", HTML);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let (code, res, text) = r.send(b.body(Body::empty()).unwrap()).await;
    (code, res.headers().clone(), text)
}

pub async fn no_js(
    r: &Rig,
    who: Option<&Who>,
    parts: &[(String, Vec<u8>)],
) -> (u16, HeaderMap, String) {
    let ct = "multipart/form-data; boundary=nocturne-boundary-7f3c";
    let mut b = Request::post("/p/tickets/new")
        .header("content-type", ct)
        .header("accept", HTML);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let body = multipart(parts);
    let b = b.header("content-length", body.len());
    let (code, res, text) = r.send(b.body(Body::from(body)).unwrap()).await;
    (code, res.headers().clone(), text)
}

pub fn hidden(h: &str, name: &str) -> Option<String> {
    let at = h.find(&format!("name=\"{name}\" value=\""))? + name.len() + 15;
    Some(h[at..at + h[at..].find('"')?].to_string())
}

pub fn clean(h: &str) {
    assert!(!h.contains("style="), "inline style");
    for s in h.split("<script").skip(1) {
        let ext = s.starts_with(" type=\"module\" src=\"/assets/");
        assert!(
            ext || s.starts_with(" type=\"application/ld+json\""),
            "inline script: {s}"
        );
    }
}
