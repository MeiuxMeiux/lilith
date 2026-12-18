//! W7-05g no-JS report page. `GET /new` from a browser (Accept `text/html`) is a full
//! page with fresh bot fields; a form POST (Accept `text/html`, no `x-csrf-token`) is
//! answered in HTML: 201 -> 303 `/new?sent=<n>`; 200 held -> the held note, form empty;
//! a refusal re-renders with the code in words, title/body refilled (never files).
//! The host renders ([`super::Host::page`]); `None` keeps JSON. Always `no-store`.

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json as j, Value};

use super::words::query;
use super::{json, TicketsWeb};

/// Where the page lives (and the 303 points).
pub const PAGE: &str = "/p/tickets/new";

/// Above the form: a filed number, a held post (nothing filed), or a refusal code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    Sent(u64),
    Held,
    Refused(String),
}

/// What the host renders: fresh bot fields, the csrf token (signed in), the raw
/// `page_url` (the host keeps own-origin paths only), the note and the refill.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub fields: Vec<(String, String)>,
    pub csrf: Option<String>,
    pub page_url: String,
    pub note: Option<Note>,
    pub title: String,
    pub body: String,
}

/// The text a refused submit carried back into the form (never files, never csrf).
#[derive(Debug, Clone, Default)]
pub(super) struct Refill {
    title: String,
    body: String,
    page_url: String,
}

impl Refill {
    pub(super) fn take(&mut self, text: &[(String, String)]) {
        let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        self.title = get("title").unwrap_or_default();
        self.body = get("body").unwrap_or_default();
        self.page_url = get("page_url").unwrap_or_default();
    }
}

/// A browser navigation or plain form post (the island always asks for JSON).
pub fn wants_html(h: &HeaderMap) -> bool {
    let a = h.get(header::ACCEPT).and_then(|v| v.to_str().ok());
    a.is_some_and(|a| a.contains("text/html"))
}

/// The form POST is a no-JS one: HTML wanted and no `x-csrf-token` header.
pub(super) fn html_post(h: &HeaderMap) -> bool {
    wants_html(h) && !h.contains_key("x-csrf-token")
}

/// `GET /new`: the page for a browser, else the JSON fields (unchanged).
pub(super) async fn form(State(w): State<TicketsWeb>, req: Request) -> Response {
    let (head, ext) = (req.headers(), req.extensions());
    if wants_html(head) {
        let (from, sent) = query(req.uri());
        let v = View {
            page_url: from.unwrap_or_default(),
            note: sent.map(Note::Sent),
            ..view(&w, head)
        };
        if let Some(r) = w.host.page(head, ext, StatusCode::OK, &v) {
            return no_store(r);
        }
    }
    let v = view(&w, head);
    let fields: serde_json::Map<String, Value> =
        v.fields.into_iter().map(|(k, v)| (k, v.into())).collect();
    let mut b = j!({ "fields": fields });
    if let Some(t) = v.csrf {
        b["csrf"] = t.into();
    }
    json(StatusCode::OK, b)
}

/// The HTML answer to a no-JS POST, from the JSON one `res` (kept if the host has none).
pub(super) async fn answer(
    w: &TicketsWeb,
    (head, ext): &(HeaderMap, Extensions),
    res: Response,
    k: Refill,
) -> Response {
    let code = res.status();
    let retry = res.headers().get(header::RETRY_AFTER).cloned();
    let (parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, 64 * 1024).await else {
        return Response::from_parts(parts, axum::body::Body::empty());
    };
    let got: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let keep = || Response::from_parts(parts.clone(), axum::body::Body::from(bytes.clone()));
    if code == StatusCode::CREATED {
        let Some(n) = got["number"].as_u64() else {
            return keep();
        };
        let to = format!("{PAGE}?sent={n}");
        return no_store((StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response());
    }
    let held = code == StatusCode::OK && got["held"] == true;
    let what = got["error"].as_str().unwrap_or("internal").to_owned();
    let (note, k) = match held {
        true => (Note::Held, Refill::default()),
        false => (Note::Refused(what), k),
    };
    let v = View {
        page_url: k.page_url,
        note: Some(note),
        title: k.title,
        body: k.body,
        ..view(w, head)
    };
    let Some(mut r) = w.host.page(head, ext, code, &v) else {
        return keep();
    };
    if let Some(s) = retry {
        r.headers_mut().insert(header::RETRY_AFTER, s);
    }
    no_store(r)
}

/// Fresh bot fields and, for a signed-in caller, the csrf token.
fn view(w: &TicketsWeb, head: &HeaderMap) -> View {
    let csrf = w.host.who(head).and_then(|_| w.host.csrf(head));
    View {
        fields: w.host.form(),
        csrf,
        ..View::default()
    }
}

fn no_store(mut r: Response) -> Response {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
