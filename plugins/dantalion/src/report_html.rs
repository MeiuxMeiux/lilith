//! The HTML report dump: the same content as the CSV, escaped, self-contained.

use std::fmt::Write as _;

use crate::report::{esc, excerpt, hash12, Report};

/// A self-contained HTML page with the same content as [`csv`].
pub fn html(r: &Report<'_>) -> String {
    let mut o =
        String::from("<!doctype html><meta charset=\"utf-8\"><title>Dantalion report</title>");
    let _ = write!(
        o,
        "<h1>{}</h1><p><code>{}</code></p>",
        esc(&r.entity.name),
        esc(&r.query())
    );
    let _ = write!(
        o,
        "<p>rows: {} buckets, {} items</p><table><tr>",
        r.buckets.len(),
        r.items.len()
    );
    for h in [
        "community",
        "from",
        "n",
        "pos",
        "neg",
        "neu",
        "raw",
        "shrunk",
        "sample",
    ] {
        let _ = write!(o, "<th>{h}</th>");
    }
    o.push_str("</tr>");
    for b in r.buckets {
        let small = if b.small { "small" } else { "ok" };
        let _ = write!(
            o,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{small}</td></tr>",
            esc(&b.community), b.from, b.n, b.pos, b.neg, b.neu, b.raw, b.shrunk
        );
    }
    o.push_str("</table><table><tr><th>id</th><th>community</th><th>label</th><th>author</th><th>excerpt</th></tr>");
    for (i, l, h) in r.items {
        let who = if *h { " (person)" } else { "" };
        let _ = write!(
            o,
            "<tr><td>{}</td><td>{}</td><td>{}{who}</td><td>{}</td><td>{}</td></tr>",
            esc(&i.id),
            esc(&i.community),
            l.as_str(),
            hash12(&i.author_hash),
            esc(&excerpt(i))
        );
    }
    o.push_str("</table>");
    o
}
