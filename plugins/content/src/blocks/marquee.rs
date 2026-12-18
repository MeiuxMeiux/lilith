//! The `marquee` block (DD-43): a ribbon of short phrases, stored as
//! `{"kind":"marquee","items":["Birthdays","Prom"]}`. All HTML is the skin's (`block/marquee.rs`):
//! a plain list unless the skin animates it. Too many items or an over-long one lowers to a
//! plain bullet list, so nothing is lost; no items lowers to the placeholder.

use lilith_skin::render::{MARQUEE_MAX_ITEM, MARQUEE_MAX_ITEMS};

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Every item non-blank and short, and 1..=MARQUEE_MAX_ITEMS of them.
pub fn ok(items: &[String]) -> bool {
    let short = |i: &String| !i.trim().is_empty() && i.chars().count() <= MARQUEE_MAX_ITEM;
    (1..=MARQUEE_MAX_ITEMS).contains(&items.len()) && items.iter().all(short)
}

pub(super) fn lower(items: Vec<String>) -> S {
    match (ok(&items), items.is_empty()) {
        (true, _) => S::Marquee { items },
        (false, false) => S::List {
            ordered: false,
            items,
        },
        (false, true) => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// Portable markdown: a bullet list (a ribbon reads as a list in plain text).
pub fn markdown(items: &[String]) -> String {
    items
        .iter()
        .map(|i| format!("- {}", md_esc(i)))
        .collect::<Vec<_>>()
        .join("\n")
}
