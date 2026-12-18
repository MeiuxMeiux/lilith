//! Test rig: a temp product dir (lilith.toml + data/ + a fake built shell), booted with a
//! clean environment and replay-only egress; requests go through tower oneshot.
#![allow(dead_code)]

use std::path::Path;

use axum::body::Body;
use axum::http::{Request, Response};
use axum::Router;
use http_body_util::BodyExt;
use lilithd::{app, boot, ui, BootOptions, Booted};
use tower::ServiceExt;

pub mod clocks;
mod who;
pub use who::Who;

pub const TOML: &str = "name = \"Nocturne\"\nslug = \"nocturne\"\ndata_dir = \"data\"\n";
pub const SHELL_JS: &str = "export const shell = 'nocturne';\n";

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub booted: Booted,
    pub app: Router,
}

pub fn opts(dir: &Path) -> BootOptions {
    BootOptions {
        config: dir.join("lilith.toml"),
        listen: "127.0.0.1:8787".into(),
        egress_fixtures: Some(dir.join("fixtures")),
        ui_dist: dir.join("dist"),
    }
}

/// A fresh product dir, booted once.
pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), TOML).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    reboot(dir)
}

/// The fictional Nocturne price book (unapproved), for `/build`.
pub const BOOK: &str = include_str!("../../../../fixtures/nocturne/offer/price-book.toml");

/// A product dir whose lilith.toml names `offer/price-book.toml` holding `book`.
pub fn with_book(book: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!("{TOML}\n[offer]\nbook = \"offer/price-book.toml\"\n");
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("offer")).unwrap();
    std::fs::write(dir.path().join("offer/price-book.toml"), book).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    reboot(dir)
}

/// Boot (again) on an existing product dir.
pub fn reboot(dir: tempfile::TempDir) -> Rig {
    let o = opts(dir.path());
    let booted = boot(&o, Vec::new()).unwrap();
    let assets = ui::Assets::load(&o.ui_dist).unwrap();
    let app = app(&booted, assets);
    Rig { dir, booted, app }
}

impl Rig {
    /// Enable every compiled plugin (dependencies first: retry until nothing changes).
    pub fn enable_all(&self) {
        let p = &self.booted.state.plugins;
        let ids: Vec<String> = p.ids().to_vec();
        for _ in 0..ids.len() {
            for id in ids.iter().filter(|id| !p.is_enabled(id).unwrap()) {
                let _ = p.enable(id);
            }
        }
        for id in &ids {
            assert!(p.is_enabled(id).unwrap(), "plugin {id} would not enable");
        }
    }

    pub async fn send(&self, req: Request<Body>) -> (u16, Response<Body>, String) {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let code = res.status().as_u16();
        let (parts, body) = res.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).to_string();
        (code, Response::from_parts(parts, Body::empty()), text)
    }

    /// `method url` as `who` (cookie + CSRF when given), with an optional JSON body.
    pub async fn call(
        &self,
        method: &str,
        url: &str,
        who: Option<&Who>,
        csrf: bool,
        body: Option<&str>,
    ) -> (u16, Response<Body>, String) {
        let mut b = Request::builder().method(method).uri(url);
        if let Some(w) = who {
            b = b.header("cookie", w.cookie());
            if csrf {
                b = b.header("x-csrf-token", &w.issued.csrf);
            }
        }
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        self.send(b.body(Body::from(body.unwrap_or("").to_string())).unwrap())
            .await
    }
}

pub fn parse(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap_or_else(|e| panic!("not JSON ({e}): {s}"))
}
