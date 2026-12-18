//! The `quote_card` block: a live hourly price card (rate, minimum, cap, gratuity). All HTML is
//! the skin's [`QuoteCard`]; the `quote` island adds the hour slider. Bad shape = placeholder.

pub use lilith_skin::render::quote::QuoteCard;

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Lower to the skin card; out-of-range numbers or long text become the placeholder.
pub(super) fn lower(b: QuoteCard) -> S {
    match b.ok() {
        true => S::QuoteCard(b),
        false => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// Searchable words: the title, the note and the minimum-hours price line.
pub fn words(b: &QuoteCard) -> Vec<String> {
    let line = b.ok().then(|| b.line(b.min_hours));
    b.title
        .iter()
        .chain(b.note.iter())
        .cloned()
        .chain(line)
        .collect()
}

/// Markdown: the title and the minimum-hours line (the facts, as text).
pub fn markdown(b: &QuoteCard) -> String {
    if !b.ok() {
        return PLACEHOLDER.into();
    }
    let t = b.title.as_deref().filter(|t| !t.trim().is_empty());
    let head = format!("## {}\n\n", md_esc(t.unwrap_or("Price")));
    let note = b.note.as_deref().filter(|n| !n.trim().is_empty());
    let mut s = head
        + &md_esc(&format!(
            "{} an hour, {}-hour minimum. {}",
            lilith_skin::render::quote::money(b.rate_cents),
            b.min_hours,
            b.line(b.min_hours)
        ));
    if let Some(n) = note {
        s += &format!("\n\n{}", md_esc(n));
    }
    s
}
