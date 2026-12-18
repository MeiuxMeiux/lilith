//! Feedback pin mount (feedback kit). A curtained HTML page that a live preview cookie or a
//! `curtain.preview` staff session let by gets one `<div data-island="pin">` before its last
//! `</body>`; the island loader then fetches `site-islands/pin.js`. The public (teaser or
//! curtain off) never gets the mount, so public pages load no feedback code. Those answers
//! are already `private, no-store` and vary by Cookie (curtain `layer::mark`). Only a 200
//! `text/html` answer under [`MAX`] bytes is touched, and only while tickets is on. A page
//! with no island of its own has no loader script, so the hashed loader is added with the
//! mount when its `src` is not already on the page.

use axum::body::{to_bytes, Body, HttpBody};
use axum::http::{header, StatusCode};
use axum::response::Response;

/// The mount the island loader upgrades (no inline script or style).
pub const MOUNT: &str = "<div class=\"li-pin\" data-island=\"pin\"></div>";
/// Pages bigger than this pass through untouched.
pub const MAX: usize = 4 * 1024 * 1024;

fn html_ok(res: &Response) -> bool {
    res.status() == StatusCode::OK
        && res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/html"))
        && res.headers().get(header::CONTENT_ENCODING).is_none()
}

/// The hashed islands loader's `src` (computed once).
fn loader_src() -> &'static str {
    static SRC: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SRC.get_or_init(|| crate::site::islands::loader().0)
}

/// `html` with [`MOUNT`] (and the loader script for `src` when the page lacks it) before
/// its last `</body>`; `None` when there is none.
pub fn mounted(html: &str, src: &str) -> Option<String> {
    let at = html.rfind("</body>")?;
    let script = match html.contains(&format!("src=\"{src}\"")) {
        true => String::new(),
        false => format!("<script type=\"module\" src=\"{src}\"></script>"),
    };
    Some(format!("{}{MOUNT}{script}{}", &html[..at], &html[at..]))
}

/// The answer with the pin mount added (see the module docs); anything else as it was.
pub async fn inject(res: Response) -> Response {
    if !html_ok(&res) {
        return res;
    }
    // A known size under the cap only (rendered pages are full bodies), so the read below
    // never stops halfway; a stream or a big page passes through untouched.
    if HttpBody::size_hint(res.body())
        .upper()
        .is_none_or(|n| n > MAX as u64)
    {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, MAX).await else {
        return Response::from_parts(parts, Body::empty());
    };
    let out = match std::str::from_utf8(&bytes)
        .ok()
        .and_then(|h| mounted(h, loader_src()))
    {
        Some(s) => Body::from(s),
        None => Body::from(bytes),
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_goes_before_the_last_body_close() {
        let src = "/assets/islands.ab.js";
        let tag = format!("<script type=\"module\" src=\"{src}\"></script>");
        let got = mounted("<html><body><p>&lt;/body&gt;</p></body></html>", src).unwrap();
        let want = format!("<html><body><p>&lt;/body&gt;</p>{MOUNT}{tag}</body></html>");
        assert_eq!(got, want);
        let has = format!("<html><body>{tag}</body></html>");
        let got = mounted(&has, src).unwrap();
        assert_eq!(got.matches(&tag).count(), 1, "loader not doubled: {got}");
        assert!(mounted("<p>no body</p>", src).is_none());
    }
}
