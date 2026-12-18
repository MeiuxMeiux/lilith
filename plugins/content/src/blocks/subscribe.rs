//! The `subscribe` block: a call-to-action linking to the mail plugin's guarded signup
//! page for one list (double opt-in, bot-checked by the host there). It stores the list
//! slug, title, intro, consent note and button text. All HTML is the skin's
//! [`Subscribe`]. Bad shape = placeholder.

pub use lilith_skin::render::subscribe::Subscribe;

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Lower to the skin block; a bad block becomes the placeholder paragraph.
pub(super) fn lower(s: Subscribe) -> S {
    match s.ok() {
        true => S::Subscribe(s),
        false => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// The skin HTML; a bad block becomes the placeholder text.
pub fn html(s: &Subscribe) -> String {
    match s.ok() {
        true => s.html(),
        false => PLACEHOLDER.into(),
    }
}

/// Searchable words: title, intro and the button text.
pub fn words(s: &Subscribe) -> Vec<String> {
    s.title
        .iter()
        .chain(s.intro.iter())
        .cloned()
        .chain([s.button_text().to_string()])
        .collect()
}

/// Markdown: the title (or a plain name) and the signup link.
pub fn markdown(s: &Subscribe) -> String {
    if !s.ok() {
        return PLACEHOLDER.into();
    }
    let t = s.title.as_deref().filter(|t| !t.trim().is_empty());
    format!(
        "## {}\n\n[{}]({})",
        md_esc(t.unwrap_or("Subscribe")),
        md_esc(s.button_text()),
        s.href()
    )
}
