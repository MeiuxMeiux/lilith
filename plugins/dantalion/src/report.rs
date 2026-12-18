//! Report dumps (W7-02): CSV and HTML of an entity's buckets and the items behind them.
//! Each names its query and row count up top; authors appear only as a 12-character
//! hash prefix (the archive never held a name). HTML is escaped, no script, no remote.

use std::fmt::Write as _;

use crate::aggregate::{Bucket, Period};
use crate::entity::Entity;
use crate::label::Label;
use crate::ItemRow;

/// Everything one dump shows.
#[derive(Debug, Clone)]
pub struct Report<'a> {
    pub entity: &'a Entity,
    pub community: Option<&'a str>,
    pub period: Period,
    pub buckets: &'a [Bucket],
    pub items: &'a [(ItemRow, Label, bool)],
}

impl Report<'_> {
    /// The query line both dumps print.
    pub fn query(&self) -> String {
        format!(
            "entity={} terms=\"{}\" community={} period={}",
            self.entity.name,
            self.entity.terms,
            self.community.unwrap_or("*"),
            self.period.as_str()
        )
    }
}

pub(crate) fn hash12(h: &Option<String>) -> String {
    h.as_deref()
        .map(|h| h.chars().take(12).collect())
        .unwrap_or_default()
}

pub(crate) fn excerpt(i: &ItemRow) -> String {
    let t = if i.title.is_empty() {
        &i.body
    } else {
        &i.title
    };
    t.chars().take(160).collect()
}

/// A CSV field: quoted, inner quotes doubled; a leading formula sign is defused.
fn cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// CSV: `# query`, `# rows` lines, the bucket table, a blank line, the item table.
pub fn csv(r: &Report<'_>) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# query: {}", r.query().replace('\n', " "));
    let _ = writeln!(
        o,
        "# rows: {} buckets, {} items",
        r.buckets.len(),
        r.items.len()
    );
    o.push_str("community,from,to,n,pos,neg,neu,human,raw,shrunk,small\n");
    for b in r.buckets {
        let _ = writeln!(
            o,
            "{},{},{},{},{},{},{},{},{},{},{}",
            cell(&b.community),
            b.from,
            b.to,
            b.n,
            b.pos,
            b.neg,
            b.neu,
            b.human,
            b.raw,
            b.shrunk,
            b.small
        );
    }
    o.push_str("\nid,community,created_at,label,human,author,excerpt\n");
    for (i, l, h) in r.items {
        let _ = writeln!(
            o,
            "{},{},{},{},{},{},{}",
            cell(&i.id),
            cell(&i.community),
            i.created_at,
            l.as_str(),
            h,
            hash12(&i.author_hash),
            cell(&excerpt(i))
        );
    }
    o
}

/// HTML-escape text.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub use crate::report_html::html;
