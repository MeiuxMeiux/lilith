//! Server-side step pages: plain HTML in the product skin's sheet, no script and no
//! inline style, so every step works without JavaScript. All text is escaped.

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::copy::Copy;
use crate::model::StepKind;

/// The consent line when a capture variant sets none.
pub const CONSENT: &str = "Email me about this. I can leave any time.";

/// One step page to render.
#[derive(Debug)]
pub struct View<'a> {
    pub title: &'a str,
    pub kind: StepKind,
    pub copy: &'a Copy,
    /// This step's address (`/p/funnels/<slug>/<pos>`), the capture form's action.
    pub here: String,
    /// The next step's address, when there is one.
    pub next: Option<String>,
    /// Hidden fields: bot check and the variant shown.
    pub hidden: Vec<(String, String)>,
    /// A short note above the form (a refused address).
    pub note: Option<&'static str>,
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

fn or<'a>(s: &'a str, d: &'a str) -> &'a str {
    if s.trim().is_empty() {
        d
    } else {
        s
    }
}

/// The consent text a capture variant shows (and the lead stores).
pub fn consent(c: &Copy) -> &str {
    or(&c.consent, CONSENT)
}

fn form(v: &View<'_>) -> String {
    let hidden: String = v
        .hidden
        .iter()
        .map(|(k, x)| {
            format!(
                "<input type=\"hidden\" name=\"{}\" value=\"{}\">",
                esc(k),
                esc(x)
            )
        })
        .collect();
    let note = v
        .note
        .map(|n| format!("<p class=\"li-note\" role=\"alert\">{}</p>", esc(n)));
    format!(
        "{}<form class=\"li-contact li-funnel-form\" method=\"post\" action=\"{}\">{hidden}\
         <label class=\"li-field li-contact-email\"><span>Email</span>\
         <input type=\"email\" name=\"email\" maxlength=\"200\" autocomplete=\"email\" required>\
         </label><p class=\"li-consent\">{}</p>\
         <button type=\"submit\" class=\"li-contact-send\">{}</button></form>",
        note.unwrap_or_default(),
        esc(&v.here),
        esc(consent(v.copy)),
        esc(or(&v.copy.button, "Sign up")),
    )
}

/// The page body inside `<main>`.
pub fn body(v: &View<'_>) -> String {
    let c = v.copy;
    let mut o = format!(
        "<section class=\"li-funnel li-funnel-{}\"><h1>{}</h1>",
        v.kind.as_str(),
        esc(or(&c.headline, v.title))
    );
    for para in c.text.split("\n\n").filter(|p| !p.trim().is_empty()) {
        o.push_str(&format!("<p>{}</p>", esc(para.trim())));
    }
    match (v.kind, &v.next) {
        (StepKind::Capture, _) => o.push_str(&form(v)),
        (_, Some(next)) => o.push_str(&format!(
            "<p><a class=\"li-button\" href=\"{}\">{}</a></p>",
            esc(next),
            esc(or(&c.button, "Continue"))
        )),
        (_, None) => {}
    }
    o.push_str("</section>");
    o
}

/// The whole document, `no-store` (a page may carry a fresh bot token).
pub fn page(code: StatusCode, v: &View<'_>, cookie: Option<String>) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><link rel=\"stylesheet\" href=\"/assets/skin.css\"></head>\
         <body><main>{}</main></body></html>",
        esc(v.title),
        body(v)
    );
    let mut r = (code, html).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    if let Some(v) = cookie.and_then(|c| header::HeaderValue::from_str(&c).ok()) {
        h.insert(header::SET_COOKIE, v);
    }
    r
}
