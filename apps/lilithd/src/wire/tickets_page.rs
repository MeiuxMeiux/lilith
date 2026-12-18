//! W7-05g lilithd half of the no-JS report page: lilith-skin renders the body
//! ([`SkinHtml`]: the form refilled, the note in words), worn in the site chrome when the
//! public site is up ([`Chrome`], layered per app by `app()`), else a minimal own page
//! (no script, no style). Always `no-store`.

use axum::http::{header, Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_plugin_tickets::web::page::PAGE;
use lilith_plugin_tickets::web::words::{words, HELD};
use lilith_plugin_tickets::web::{Note, View};
use lilith_skin::render::report::REPORT_KINDS;
use lilith_skin::render::report::{render_report_page, BotFields, ReportForm, ReportNote};
use lilith_skin::render::SkinHtml;

/// The page title (and `<title>` of the bare page).
pub const TITLE: &str = "Report a problem";

/// The public site the page is worn in, per app (`None` = site off: bare page).
#[cfg(feature = "content")]
#[derive(Debug, Clone)]
pub struct Chrome(pub Option<std::sync::Arc<crate::site::Site>>);

/// The full page for `v` with status `code`.
pub fn page(head: &HeaderMap, ext: &Extensions, code: StatusCode, v: &View) -> Response {
    let body = body(v);
    #[cfg(feature = "content")]
    if let Some(Chrome(Some(site))) = ext.get::<Chrome>() {
        return site.wrap(head, code, (PAGE, TITLE), &body);
    }
    let _ = (head, ext);
    bare(code, &body)
}

/// The skin-rendered body: fresh bot fields, csrf, own-origin page_url, refill, note.
pub fn body(v: &View) -> SkinHtml {
    let get = |k: &str| {
        v.fields
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, x)| x.clone())
    };
    let f = ReportForm {
        fields: BotFields {
            t: get("_t").unwrap_or_default(),
            n: get("_n").unwrap_or_default(),
            pc: get("_pc"),
        },
        csrf: v.csrf.clone(),
        page_url: v.page_url.clone(),
        kinds: REPORT_KINDS,
        title: v.title.clone(),
        body: v.body.clone(),
    };
    let note = v.note.as_ref().map(|n| match n {
        Note::Sent(x) => ReportNote::Sent(*x),
        Note::Held => ReportNote::Held(HELD.to_owned()),
        Note::Refused(c) => ReportNote::Refused(words(c).to_owned()),
    });
    render_report_page(&f, note.as_ref())
}

/// The page without the site: doctype, title, the skin sheet and `<main>`.
fn bare(code: StatusCode, body: &SkinHtml) -> Response {
    let h = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{TITLE}</title><link rel=\"stylesheet\" href=\"/assets/skin.css\"></head>\
         <body><main>{}</main></body></html>",
        body.as_str()
    );
    let mut r = (code, h).into_response();
    let hs = r.headers_mut();
    let html = HeaderValue::from_static("text/html; charset=utf-8");
    hs.insert(header::CONTENT_TYPE, html);
    hs.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
