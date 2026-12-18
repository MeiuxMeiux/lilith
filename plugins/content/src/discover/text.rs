//! Block text lowering for search and summaries: the plain words of a document, no
//! markup. Unknown or malformed blocks contribute nothing; `columns` recurse up to the
//! skin's depth cap. The output is capped so one huge post cannot bloat the index.

use serde_json::Value;

use crate::blocks::{ContentBlock, MAX_DEPTH};

/// Largest lowered text kept per node (bytes, cut on a char boundary).
pub const MAX_TEXT: usize = 64 * 1024;
/// Derived summaries are at most this many characters (plus an ellipsis).
pub const SUMMARY_CHARS: usize = 200;

fn push(out: &mut Vec<String>, s: &str) {
    let s = s.trim();
    if !s.is_empty() {
        out.push(s.to_string());
    }
}

fn walk(v: &Value, depth: usize, out: &mut Vec<String>) {
    let Some(b) = ContentBlock::parse(v) else {
        return;
    };
    use ContentBlock::*;
    match b {
        RichText { spans } => push(
            out,
            &spans.iter().map(|s| s.text.as_str()).collect::<String>(),
        ),
        Heading { text, .. } | Plugin { text, .. } => push(out, &text),
        TextFx(b) => push(out, &b.text),
        Links(b) => b.words().for_each(|w| push(out, w)),
        MixList(b) => b.words().for_each(|w| push(out, w)),
        NextEvent(b) | EventsList(b) => b.words().for_each(|w| push(out, w)),
        Coin(b) => b.words().for_each(|w| push(out, w)),
        Subscribe(s) => crate::blocks::subscribe::words(&s)
            .iter()
            .for_each(|w| push(out, w)),
        PostList(b) => b.title.iter().for_each(|w| push(out, w)),
        FlavorGallery(b) => b.words().for_each(|w| push(out, w)),
        BookingForm(b) => crate::blocks::booking_form::words(&b)
            .iter()
            .for_each(|w| push(out, w)),
        QuoteCard(b) => crate::blocks::quote_card::words(&b)
            .iter()
            .for_each(|w| push(out, w)),
        ContactForm(c) => crate::blocks::contact_form::words(&c)
            .iter()
            .for_each(|w| push(out, w)),
        Image(i) => push(out, &i.alt),
        Gallery { images } => images.iter().for_each(|i| push(out, &i.alt)),
        Hero { title, text, cta } => {
            push(out, &title);
            push(out, &text);
            cta.iter().for_each(|c| push(out, &c.label));
        }
        Cta(l) => push(out, &l.label),
        Embed { title, .. } => push(out, &title),
        Code { code, .. } => push(out, &code),
        Quote { text, cite } => {
            push(out, &text);
            cite.iter().for_each(|c| push(out, c));
        }
        List { items, .. } | Marquee { items } => items.iter().for_each(|i| push(out, i)),
        Columns { columns } if depth < MAX_DEPTH => {
            for b in columns.iter().flatten() {
                walk(b, depth + 1, out);
            }
        }
        Columns { .. } => {}
    }
}

/// Append `next` to `s` with a sentence break: `. ` between top-level blocks, or only the
/// space when `s` already ends a sentence (no double stop; DOGFOOD-04).
fn sentence(s: &mut String, next: &str) {
    if !s.is_empty() {
        if !s.ends_with(['.', '!', '?', '\u{2026}', ':', ';']) {
            s.push('.');
        }
        s.push(' ');
    }
    s.push_str(next);
}

/// The plain text of a document: words inside a block joined by single spaces, top-level
/// blocks joined as sentences ("Nocturne. Welcome to Nocturne.").
pub fn lower(doc: &[Value]) -> String {
    let mut s = String::new();
    for v in doc {
        let mut parts = Vec::new();
        walk(v, 0, &mut parts);
        if !parts.is_empty() {
            sentence(&mut s, &parts.join(" "));
        }
    }
    if s.len() > MAX_TEXT {
        let mut cut = MAX_TEXT;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
    }
    s
}

/// First [`SUMMARY_CHARS`] characters of `text` (whitespace collapsed), `…` if cut.
pub fn summary(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= SUMMARY_CHARS {
        return flat;
    }
    let mut s: String = flat.chars().take(SUMMARY_CHARS).collect();
    s.truncate(s.trim_end().len());
    s.push('\u{2026}');
    s
}
