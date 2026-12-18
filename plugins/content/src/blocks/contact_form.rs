//! The `contact_form` block (DS-20): the public contact form. It stores the title, intro,
//! target mailbox (a local part; none = the catch-all), field overrides (optional fields
//! on/off, relabel; required ones stay on), button and thanks text. All HTML is the
//! skin's [`ContactForm`]; submissions post to intake, which threads them into the
//! mailbox. Bad shape = placeholder.

pub use lilith_skin::render::contact::ContactForm;

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Lower to the skin form; a bad block becomes the placeholder.
pub(super) fn lower(c: ContactForm) -> S {
    match c.ok() {
        true => S::Contact(c),
        false => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// Searchable words: title, intro and the live field labels.
pub fn words(c: &ContactForm) -> Vec<String> {
    let labels = c.live().into_iter().map(|f| f.1);
    c.title
        .iter()
        .chain(c.intro.iter())
        .cloned()
        .chain(labels)
        .collect()
}

/// Markdown: the title (or a plain name) and a note that the form lives on the site.
pub fn markdown(c: &ContactForm) -> String {
    if !c.ok() {
        return PLACEHOLDER.into();
    }
    let t = c.title.as_deref().filter(|t| !t.trim().is_empty());
    format!("## {}\n\n_Contact form_", md_esc(t.unwrap_or("Contact")))
}
