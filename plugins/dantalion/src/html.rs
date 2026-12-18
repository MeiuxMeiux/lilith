//! The no-JS GUI pages (W7-02): home (communities + entities), a community's threads,
//! a thread, search results, an entity page whose every number links to its rows.
//! Escaped text only, no script, no remote assets; a plain search box, no native
//! checkboxes, radios or selects. No inline style either (the host CSP is style-src
//! 'self'): the sheet is `GET /p/dantalion/style.css` ([`css`]).

use std::fmt::Write as _;

use axum::http::StatusCode;
use axum::response::Response;

use crate::browse::Community;
use crate::report::esc;
use crate::web::typed;
use crate::{Entity, ItemRow};

pub(crate) const BASE: &str = "/p/dantalion";
/// The host's Listen page (lilithd `/dantalion/listen`, gated on `dantalion.view` there
/// too); every page here already passed the `dantalion.view` gate, so the link shows
/// only to callers who may follow it.
pub(crate) const LISTEN: &str = "/dantalion/listen";
const CSS: &str = "body{font:15px/1.5 system-ui,sans-serif;max-width:60rem;margin:1rem auto;padding:0 1rem}
table{border-collapse:collapse}td,th{padding:.2rem .6rem;border-bottom:1px solid #8884;text-align:left}
.small{opacity:.6}nav a{margin-right:1rem}nav form{display:inline}";

pub(crate) fn page(title: &str, body: &str) -> Response {
    let mut o = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{} - Dantalion</title><link rel=\"stylesheet\" href=\"{BASE}/style.css\">",
        esc(title)
    );
    let _ = write!(o, "<nav aria-label=\"Dantalion\"><a href=\"{BASE}\">Archive</a><a href=\"{LISTEN}\">Listen</a><form action=\"{BASE}/search\"><input name=\"q\" type=\"search\" placeholder=\"Search\" aria-label=\"Search\"></form></nav><h1>{}</h1>{body}", esc(title));
    typed(StatusCode::OK, o, "text/html; charset=utf-8")
}

/// `GET /style.css`: the pages' one sheet.
pub(crate) fn css() -> Response {
    typed(StatusCode::OK, CSS.to_string(), "text/css; charset=utf-8")
}

pub(crate) fn item_li(o: &mut String, i: &ItemRow, link: bool) {
    let text = if i.title.is_empty() {
        &i.body
    } else {
        &i.title
    };
    let text: String = text.chars().take(300).collect();
    let tid = i.thread_id.as_deref().unwrap_or(&i.id);
    if link {
        let _ = write!(
            o,
            "<li><a href=\"{BASE}/t/{}\">{}</a> <span class=small>{} / {}</span></li>",
            esc(tid),
            esc(&text),
            esc(&i.community),
            i.created_at
        );
    } else {
        let _ = write!(
            o,
            "<li>{} <span class=small>{}</span></li>",
            esc(&text),
            i.created_at
        );
    }
}

pub fn home(cs: &[Community], es: &[Entity]) -> Response {
    let mut o = String::from("<h2>Communities</h2><ul>");
    for c in cs {
        let _ = write!(o, "<li><a href=\"{BASE}/c/{0}\">{0}</a> <span class=small>{1} posts, {2} comments</span></li>", esc(&c.community), c.posts, c.comments);
    }
    o.push_str("</ul><h2>Entities</h2><ul>");
    for e in es {
        let _ = write!(
            o,
            "<li><a href=\"{BASE}/e/{0}\">{0}</a> <span class=small>{1}</span></li>",
            esc(&e.name),
            esc(&e.terms)
        );
    }
    o.push_str("</ul>");
    page("Archive", &o)
}

pub fn community(c: &str, v: &[ItemRow]) -> Response {
    let mut o = String::from("<ul>");
    v.iter().for_each(|i| item_li(&mut o, i, true));
    o.push_str("</ul>");
    if let Some(last) = v.last().filter(|_| v.len() as i64 == crate::browse::PAGE) {
        let _ = write!(
            o,
            "<a href=\"{BASE}/c/{}?before={}\">Older</a>",
            esc(c),
            last.created_at
        );
    }
    page(c, &o)
}

pub fn thread(id: &str, post: Option<&ItemRow>, cs: &[ItemRow]) -> Response {
    let mut o = String::new();
    if let Some(p) = post {
        let _ = write!(
            o,
            "<p>{}</p><p class=small>{} / score {}</p>",
            esc(&p.body),
            esc(&p.community),
            p.score
        );
    }
    o.push_str("<h2>Comments</h2><ul>");
    cs.iter().for_each(|i| item_li(&mut o, i, false));
    o.push_str("</ul>");
    page(post.map_or(id, |p| p.title.as_str()), &o)
}

pub fn search(q: &str, v: &[ItemRow]) -> Response {
    let mut o = format!("<p>{} results</p><ul>", v.len());
    v.iter().for_each(|i| item_li(&mut o, i, true));
    o.push_str("</ul>");
    page(&format!("Search: {q}"), &o)
}
pub use crate::html_entity::entity;
