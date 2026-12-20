//! `GET /brand/{file}`: the icon files a product names in brand.toml `[head]` (`/brand/<name>`),
//! read from `<product>/brand/` at boot into memory. Only named files with a known type and
//! at most [`MAX_BYTES`] are kept, so nothing else in `brand/` (notes, media) is ever served.
//! The kernel's fixed CSP (no inline script) rides on every answer, SVG too. Unnamed = 404.

use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

use axum::extract;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

/// Largest icon file kept (bytes); a bigger one is skipped with a warning.
pub const MAX_BYTES: u64 = 256 * 1024;

type Files = HashMap<String, (&'static str, Vec<u8>)>;
static FILES: RwLock<Option<Files>> = RwLock::new(None);

/// The content type for an icon file name; `None` = not served.
fn kind(name: &str) -> Option<&'static str> {
    Some(match name.rsplit_once('.')?.1 {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "webmanifest" => "application/manifest+json",
        _ => return None,
    })
}

/// Keep the `/brand/<name>` files among `links` from the `brand` dir (replaces the last set; none = forget all).
pub(crate) fn load(brand: &Path, links: &[(String, String)]) {
    let out = collect(brand, links);
    if let Ok(mut f) = FILES.write() {
        *f = Some(out);
    }
}

fn collect(brand: &Path, links: &[(String, String)]) -> Files {
    let mut out = Files::new();
    for (_, p) in links {
        let Some(name) = p.strip_prefix("/brand/").filter(|n| !n.contains('/')) else {
            continue;
        };
        let Some(ctype) = kind(name) else {
            tracing::warn!("brand.toml [head] {p}: not an icon type, not served");
            continue;
        };
        let file = brand.join(name);
        match std::fs::metadata(&file) {
            Ok(m) if m.is_file() && m.len() <= MAX_BYTES => match std::fs::read(&file) {
                Ok(bytes) => drop(out.insert(name.to_string(), (ctype, bytes))),
                Err(e) => tracing::warn!(path = %file.display(), "brand icon unread: {e}"),
            },
            _ => tracing::warn!(path = %file.display(), "brand icon missing or over {MAX_BYTES} B"),
        }
    }
    out
}

pub(crate) async fn serve(extract::Path(file): extract::Path<String>) -> Response {
    let hit = FILES
        .read()
        .ok()
        .and_then(|f| f.as_ref()?.get(&file).cloned());
    answer(hit)
}

fn answer(hit: Option<(&'static str, Vec<u8>)>) -> Response {
    let Some((ctype, bytes)) = hit else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, ctype),
            (header::CACHE_CONTROL, "public, max-age=3600"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(paths: &[&str]) -> Vec<(String, String)> {
        paths
            .iter()
            .map(|p| ("icon".into(), p.to_string()))
            .collect()
    }

    #[tokio::test]
    async fn serves_only_named_icon_files_and_types_them() {
        let dir = tempfile::tempdir().unwrap();
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>";
        let put = |n: &str, b: &[u8]| std::fs::write(dir.path().join(n), b).unwrap();
        put("icon.svg", svg.as_bytes());
        put("icon-180.png", b"\x89PNG");
        put("brand.toml", b"name = \"x\"");
        put("notes.txt", b"private");
        put("big.png", &vec![0u8; MAX_BYTES as usize + 1]);
        let named = ["/brand/icon.svg", "/brand/icon-180.png", "/brand/notes.txt"];
        let more = ["/brand/big.png", "/brand/gone.svg", "/elsewhere/icon.svg"];
        let files = collect(dir.path(), &links(&[&named[..], &more[..]].concat()));
        let get = |name: &str| answer(files.get(name).cloned());

        let r = get("icon.svg");
        assert_eq!(r.status(), StatusCode::OK);
        let h = r.headers();
        assert_eq!(h[header::CONTENT_TYPE], "image/svg+xml");
        assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        let body = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        assert_eq!(&body[..], svg.as_bytes());

        let png = get("icon-180.png");
        assert_eq!(png.headers()[header::CONTENT_TYPE], "image/png");
        let no = [
            "brand.toml",
            "notes.txt",
            "big.png",
            "gone.svg",
            "..%2Fbrand.toml",
        ];
        for no in no {
            assert_eq!(get(no).status(), StatusCode::NOT_FOUND, "{no}");
        }
    }
}
