//! The entity page: buckets whose every number links to its rows, label mix, quotes.

use std::fmt::Write as _;

use axum::response::Response;

use crate::aggregate::{Bucket, Period};
use crate::html::{item_li, page, BASE};
use crate::label::Label;
use crate::report::esc;
use crate::{Entity, ItemRow};

pub fn entity(e: &Entity, p: Period, bs: &[Bucket], items: &[(ItemRow, Label, bool)]) -> Response {
    let n = e.name.as_str();
    let mut o = format!(
        "<p class=small>terms: {} / period: {}</p><p>",
        esc(&e.terms),
        p.as_str()
    );
    for q in ["all", "week", "month"] {
        let _ = write!(o, "<a href=\"{BASE}/e/{0}?period={q}\">{q}</a> ", esc(n));
    }
    let _ = write!(o, "<a href=\"{BASE}/e/{0}/report.csv?period={1}\">CSV</a> <a href=\"{BASE}/e/{0}/report.html?period={1}\">HTML report</a></p>", esc(n), p.as_str());
    o.push_str("<table><tr><th>community</th><th>from</th><th>n</th><th>pos</th><th>neg</th><th>neu</th><th>shrunk</th></tr>");
    for b in bs {
        let rows = format!("{BASE}{}", b.rows);
        let cell =
            |v: i64, l: &str| format!("<td><a href=\"{}&amp;label={l}\">{v}</a></td>", esc(&rows));
        let cls = if b.small {
            " class=small title=\"small sample\""
        } else {
            ""
        };
        let _ = write!(
            o,
            "<tr{cls}><td>{}</td><td>{}</td><td><a href=\"{}\">{}</a></td>{}{}{}<td>{}</td></tr>",
            esc(&b.community),
            b.from,
            esc(&rows),
            b.n,
            cell(b.pos, "pos"),
            cell(b.neg, "neg"),
            cell(b.neu, "neu"),
            b.shrunk
        );
    }
    o.push_str("</table><h2>Quotes</h2><ul>");
    for (i, l, h) in items.iter().take(20) {
        let who = if *h { "person" } else { "model" };
        let _ = write!(
            o,
            "<li><b>{}</b> <span class=small>({who})</span> ",
            l.as_str()
        );
        item_li(&mut o, i, true);
        o.push_str("</li>");
    }
    o.push_str("</ul>");
    page(n, &o)
}
