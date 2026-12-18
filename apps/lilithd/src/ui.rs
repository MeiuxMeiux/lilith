//! The admin UI: the built shell (`ui/admin/shell/dist`) served under content-hashed
//! names at /admin/assets/, and one HTML page (no inline script or style) that loads it.
//! Files are read and hashed once at boot; nothing is fetched from any other origin.
//! Lazy panel chunks (`dist/chunks/*.js`, H-01) keep Vite's own hashed names (the entry and
//! each other import them by name), are served at /admin/assets/chunks/, never linked.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Router;
use sha2::{Digest, Sha256};

#[path = "admin_page.rs"]
mod gated;
pub use gated::{routes_gated, Gate, Looks, Worn};

/// Hashed name -> (content type, bytes).
#[derive(Debug, Default, Clone)]
pub struct Assets(pub BTreeMap<String, (&'static str, Arc<Vec<u8>>)>);

fn kind(ext: &str) -> Option<&'static str> {
    match ext {
        "js" | "mjs" => Some("text/javascript; charset=utf-8"),
        "css" => Some("text/css; charset=utf-8"),
        "svg" => Some("image/svg+xml"),
        "woff2" => Some("font/woff2"),
        _ => None,
    }
}

impl Assets {
    /// Read the dist dir (top level, plus `chunks/` as-is). A missing dir is an empty set.
    pub fn load(dir: &Path) -> std::io::Result<Self> {
        let mut out = BTreeMap::new();
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Ok(Self(out));
        };
        for e in std::fs::read_dir(dir.join("chunks")).into_iter().flatten() {
            let p = e?.path();
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or_default();
            if p.is_file() && chunk_name(name) {
                let bytes = Arc::new(std::fs::read(&p)?);
                out.insert(
                    format!("chunks/{name}"),
                    (kind("js").unwrap_or_default(), bytes),
                );
            }
        }
        for e in rd {
            let p = e?.path();
            let (Some(stem), Some(ext)) = (
                p.file_stem().and_then(|s| s.to_str()),
                p.extension().and_then(|s| s.to_str()),
            ) else {
                continue;
            };
            let (Some(ct), true) = (kind(ext), p.is_file()) else {
                continue;
            };
            let bytes = std::fs::read(&p)?;
            let hash: String = Sha256::digest(&bytes)
                .iter()
                .take(8)
                .map(|b| format!("{b:02x}"))
                .collect();
            out.insert(format!("{stem}.{hash}.{ext}"), (ct, Arc::new(bytes)));
        }
        Ok(Self(out))
    }

    /// The page: CSRF meta (when signed in), module scripts and stylesheets, the shell.
    pub fn page(&self, product: &str, csrf: Option<&str>) -> String {
        let mut head = String::new();
        if let Some(t) = csrf {
            head += &format!("<meta name=\"csrf-token\" content=\"{}\">", esc(t));
        }
        head += &self.links(true);
        doc(product, &head, "<li-admin-shell></li-admin-shell>")
    }

    pub(crate) fn links(&self, scripts: bool) -> String {
        let mut head = String::new();
        for (name, (ct, _)) in self.0.iter().filter(|(n, _)| !n.starts_with("chunks/")) {
            if scripts && ct.starts_with("text/javascript") {
                head += &format!("<script type=\"module\" src=\"/admin/assets/{name}\"></script>");
            } else if ct.starts_with("text/css") {
                head += &format!("<link rel=\"stylesheet\" href=\"/admin/assets/{name}\">");
            }
        }
        head
    }
}

/// A Vite chunk file name: `[A-Za-z0-9_-]+.js`, nothing else (no dots, no paths).
pub(crate) fn chunk_name(n: &str) -> bool {
    n.strip_suffix(".js").is_some_and(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

pub(crate) fn doc(product: &str, head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{0} admin</title><meta name=\"application-name\" content=\"{0}\">{head}</head><body>{body}</body></html>",
        esc(product)
    )
}

/// Paths that serve the shell page; the shell picks its mode from the path. Public ones
/// (setup, link, add-device, recover, invite) carry their token or code in the fragment or a form.
pub const PAGES: [&str; 7] = [
    "/admin",
    "/admin/",
    "/admin/setup",
    "/admin/link",
    "/admin/add-device",
    "/admin/recover",
    "/admin/invite",
];

/// Every page in [`PAGES`] and /admin/assets/{file}; every session gets the shell.
pub fn routes(assets: Assets, product: String) -> Router {
    routes_gated(assets, product, Arc::new(|_| true), None)
}

pub(crate) fn serve(a: &Assets, file: &str) -> Response {
    match a.0.get(file) {
        Some((ct, b)) => (
            [
                (header::CONTENT_TYPE, *ct),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            b.as_ref().clone(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
