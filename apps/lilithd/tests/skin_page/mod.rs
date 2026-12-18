//! Shared helpers for the skin page tests: switch the site on, GET with a raw cookie, read
//! the `<html>` tag + stylesheet href, PUT skin settings.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;

use crate::rig::{Rig, Who};

/// Enable content (the site is off without it) and return a stepped-up owner.
pub async fn site_on(r: &Rig) -> Who {
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    owner
}

/// `GET path` with a raw Cookie header: (status, body, set-cookie values).
pub async fn get(r: &Rig, path: &str, cookie: &str) -> (u16, String, Vec<String>) {
    let mut b = Request::builder().uri(path);
    if !cookie.is_empty() {
        b = b.header("cookie", cookie);
    }
    let (code, res, text) = r.send(b.body(Body::empty()).unwrap()).await;
    let set = res
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .collect();
    (code, text, set)
}

/// The `<html ...>` tag and the stylesheet href of a page.
pub fn head(html: &str) -> (String, String) {
    let i = html.find("<html").unwrap();
    let tag = html[i..i + html[i..].find('>').unwrap()].to_string();
    let at = html.find("rel=\"stylesheet\" href=\"").unwrap() + 23;
    let href = html[at..at + html[at..].find('"').unwrap()].replace("&#x2f;", "/");
    (tag, href)
}

pub async fn settings(r: &Rig, who: &Who, body: &str) -> u16 {
    let url = "/admin/api/skin/settings";
    r.call("PUT", url, Some(who), true, Some(body)).await.0
}
