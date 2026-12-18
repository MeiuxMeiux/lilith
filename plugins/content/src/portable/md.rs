//! The human-readable markdown rendering written beside each node file. Derived only:
//! import ignores `.md` files, so nothing here is ever parsed back.

use serde_json::Value;

use super::doc::Doc;
use crate::blocks::{ContentBlock as C, Mark, MAX_DEPTH, PLACEHOLDER};

/// Title heading, a front-matter summary line, then the blocks.
pub fn markdown(d: &Doc) -> String {
    let title = if d.title.is_empty() {
        &d.slug
    } else {
        &d.title
    };
    let mut out = format!("# {title}\n\n`{}` · {} · {}\n", d.path(), d.kind, d.status);
    blocks(&d.body, 0, &mut out);
    out
}

fn blocks(body: &[Value], depth: usize, out: &mut String) {
    for v in body {
        out.push('\n');
        out.push_str(&block(v, depth));
        out.push('\n');
    }
}

fn spans(spans: &[crate::blocks::Span]) -> String {
    let mut s = String::new();
    for sp in spans {
        let mut t = sp.text.clone();
        for m in &sp.marks {
            t = match m {
                Mark::Bold => format!("**{t}**"),
                Mark::Italic => format!("_{t}_"),
                Mark::Underline => t,
                Mark::Strike => format!("~~{t}~~"),
                Mark::Code => format!("`{t}`"),
                Mark::Link { href } => format!("[{t}]({href})"),
            };
        }
        s.push_str(&t);
    }
    s
}

fn block(v: &Value, depth: usize) -> String {
    let Some(b) = C::parse(v) else {
        return PLACEHOLDER.into();
    };
    match b {
        C::RichText { spans: s } => spans(&s),
        C::Heading { level, text } => {
            format!(
                "{} {text}",
                "#".repeat((usize::from(level.clamp(1, 6)) + 1).min(6))
            )
        }
        C::Image(i) => format!("![{}]({})", i.alt, i.src),
        C::Gallery { images } => images
            .iter()
            .map(|i| format!("![{}]({})", i.alt, i.src))
            .collect::<Vec<_>>()
            .join("\n"),
        C::Hero { title, text, cta } => {
            let mut s = format!("## {title}\n\n{text}");
            if let Some(l) = cta {
                s.push_str(&format!("\n\n[{}]({})", l.label, l.href));
            }
            s
        }
        C::Cta(l) => format!("[{}]({})", l.label, l.href),
        C::Embed { url, title } => {
            format!("[{}]({url})", if title.is_empty() { &url } else { &title })
        }
        C::Code { lang, code } => format!("```{lang}\n{code}\n```"),
        C::Quote { text, cite } => {
            let mut s: Vec<String> = text.lines().map(|l| format!("> {l}")).collect();
            if let Some(c) = cite {
                s.push(format!("> — {c}"));
            }
            s.join("\n")
        }
        C::List { ordered, items } => items
            .iter()
            .enumerate()
            .map(|(i, t)| {
                if ordered {
                    format!("{}. {t}", i + 1)
                } else {
                    format!("- {t}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        C::Columns { columns } if depth < MAX_DEPTH => {
            let mut s = String::new();
            for col in &columns {
                s.push_str("---");
                blocks(col, depth + 1, &mut s);
            }
            s.push_str("---");
            s
        }
        C::Columns { .. } => PLACEHOLDER.into(),
        C::Plugin { name, text } => format!("[{name}] {text}"),
        C::TextFx(b) => format!(
            "{} {}",
            "#".repeat((usize::from(b.level()) + 1).min(6)),
            b.text
        ),
        C::Links(b) => b.markdown(),
        C::MixList(b) => b.markdown(),
        C::NextEvent(b) => b.markdown(true),
        C::EventsList(b) => b.markdown(false),
        C::FlavorGallery(b) => b.markdown(),
        C::BookingForm(b) => crate::blocks::booking_form::markdown(&b),
        C::QuoteCard(b) => crate::blocks::quote_card::markdown(&b),
        C::Marquee { items } => crate::blocks::marquee::markdown(&items),
        C::ContactForm(c) => crate::blocks::contact_form::markdown(&c),
        C::Coin(c) => c.markdown(),
        C::Subscribe(s) => crate::blocks::subscribe::markdown(&s),
        C::PostList(b) => format!("[posts: /{}]", b.area.trim_matches('/')),
    }
}
