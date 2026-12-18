//! The `booking_form` block (DS-14): the public date-request form. It stores only the
//! title and per-field overrides (switch a field off, relabel it; the budget band is off
//! until turned on; required fields cannot be switched off). All HTML is the skin's
//! [`BookingForm`]; the `booking` island takes it over when JS runs. Bad shape = placeholder.

pub use lilith_skin::render::booking::{BookField, BookingForm};

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Lower to the skin form; a bad override list becomes the placeholder.
pub(super) fn lower(b: BookingForm) -> S {
    match b.ok() {
        true => S::Booking(b),
        false => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// Searchable words: the title and the live field labels.
pub fn words(b: &BookingForm) -> Vec<String> {
    let labels = b.live().into_iter().map(|f| f.1);
    b.title.clone().into_iter().chain(labels).collect()
}

/// Markdown: the title (or a plain name) and a note that the form lives on the site.
pub fn markdown(b: &BookingForm) -> String {
    if !b.ok() {
        return PLACEHOLDER.into();
    }
    let t = b.title.as_deref().filter(|t| !t.trim().is_empty());
    format!(
        "## {}\n\n_Booking request form_",
        md_esc(t.unwrap_or("Booking request"))
    )
}
