//! DS-14: server-rendered public forms without JS. The cached page keeps a slot
//! `<span data-li-bot="KIND" hidden></span>`; each response swaps it for that form kind's
//! fresh bot fields (signed time token, single-use nonce) plus `back` = this page's path,
//! so a no-JS post passes the guard and its 303 finds the page without a `Referer` (the
//! kernel sends no-referrer). A page that had a slot is `no-store`: a nonce is good once.

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;

use super::{Site, HOME};
use crate::skin::stamp::Look;

/// Form kinds a page may carry a slot for.
const KINDS: &[&str] = &["request", "contact"];

fn esc(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn hidden(k: &str, v: &str) -> String {
    format!(
        "<input type=\"hidden\" name=\"{}\" value=\"{}\">",
        esc(k),
        esc(v)
    )
}

/// `html` with every slot filled through `fields`; `None` if it had no slot.
pub(super) fn fill(
    html: &str,
    path: &str,
    fields: impl Fn(&str) -> Vec<(String, String)>,
) -> Option<String> {
    let url = if path == HOME {
        "/".to_string()
    } else {
        format!("/{path}")
    };
    let mut out: Option<String> = None;
    for kind in KINDS {
        let slot = format!("<span data-li-bot=\"{kind}\" hidden></span>");
        let cur = out.as_deref().unwrap_or(html);
        if !cur.contains(&slot) {
            continue;
        }
        let mut with = hidden("back", &url);
        for (k, v) in fields(kind) {
            with += &hidden(&k, &v);
        }
        out = Some(cur.replace(&slot, &with));
    }
    out
}

impl Site {
    /// The `200` page `h` at slug `path`, its bot slots filled (then never stored).
    pub(super) fn bot_page(&self, h: std::sync::Arc<str>, path: &str, look: &Look) -> Response {
        let Some(h) = fill(&h, path, |k| self.wiring.bot_fields(k)) else {
            return self.wear(StatusCode::OK, &h, look);
        };
        let mut res = self.wear(StatusCode::OK, &h, look);
        let no = HeaderValue::from_static("no-store");
        res.headers_mut().insert(header::CACHE_CONTROL, no);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_slots_and_leaves_plain_pages() {
        let f = |k: &str| vec![("_t".to_string(), format!("{k}\"<"))];
        assert!(fill("<p>hi</p>", "home", f).is_none());
        let page = "<form><span data-li-bot=\"request\" hidden></span></form>";
        let out = fill(page, "book/now", f).unwrap();
        assert!(out.contains("name=\"back\" value=\"/book/now\""));
        assert!(out.contains("name=\"_t\" value=\"request&quot;&lt;\""));
        assert!(!out.contains("data-li-bot"));
        let home = fill(page, HOME, |_| Vec::new()).unwrap();
        assert!(home.contains("value=\"/\""));
    }
}
