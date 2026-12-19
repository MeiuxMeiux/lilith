//! Retire test kit (card A2-08): a host that names pages and records audit rows, a
//! JSON caller with CSRF, a file counter, and a three-upload rig.
use std::sync::{Arc, Mutex};

use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod img;

use axum::body::{to_bytes, Body};
use axum::http::{HeaderMap, Request, StatusCode};
use image::ImageFormat;
use lilith_plugin_media::Library;
use lilith_plugin_media::{routes, Caller, Consent, Host, Meta};
use serde_json::Value;
use tower::ServiceExt;

/// The fake staff host, plus page names and a recorded audit log.
pub(super) struct Audited(pub(super) common::Fake, pub(super) Mutex<Vec<String>>);

impl Host for Audited {
    fn who(&self, h: &HeaderMap) -> Option<Caller> {
        self.0.who(h)
    }
    fn can(&self, m: &str, p: &str) -> bool {
        self.0.can(m, p)
    }
    fn owner_name(&self, owner: &str) -> String {
        owner.replace("content:page:", "Page ")
    }
    fn audit(&self, actor: &str, action: &str, target: &str) -> Result<(), String> {
        self.1
            .lock()
            .unwrap()
            .push(format!("{actor} {action} {target}"));
        Ok(())
    }
}

pub(super) async fn call(
    app: &axum::Router,
    m: &str,
    path: &str,
    who: &str,
    body: &str,
) -> (StatusCode, Value) {
    let r = Request::builder().method(m).uri(path).header("x-who", who);
    let r = r
        .header("x-csrf", "ok")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let res = app.clone().oneshot(r).await.unwrap();
    let st = res.status();
    let b = to_bytes(res.into_body(), 1 << 24).await.unwrap();
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

pub(super) fn files(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| {
            if e.path().is_dir() {
                files(&e.path())
            } else {
                1
            }
        })
        .sum()
}

/// Three uploads (the first used by a published page), the router and its host.
pub(super) fn rig(
    name: &str,
) -> (
    Library,
    tempfile::TempDir,
    Arc<Audited>,
    axum::Router,
    [String; 3],
) {
    let (lib, dir) = common::library(name);
    let png = img::bytes(&img::gradient(800, 400), ImageFormat::Png);
    let up = |n: u8| {
        let mut m = Meta::new(Consent::Ours);
        m.alt = format!("Nocturne {n}");
        lib.upload(&png, &m, "admin-nyx").unwrap()
    };
    let ids = [up(1), up(2), up(3)];
    let perms = vec![
        ("admin-nyx", "media.upload"),
        ("admin-nyx", "media.manage"),
        ("editor-luna", "media.upload"),
    ];
    let host = Arc::new(Audited(common::Fake { perms }, Mutex::new(vec![])));
    let app = routes::router(lib.clone(), host.clone());
    lib.set_uses(HOME, std::slice::from_ref(&ids[0]), true)
        .unwrap();
    (lib, dir, host, app, ids)
}

pub(super) const HOME: &str = "content:page:nocturne-home";
