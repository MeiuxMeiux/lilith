//! DD-43 `Marquee`: a ribbon of short phrases. The HTML is a plain list plus a `hidden`,
//! `aria-hidden` copy, so with no skin styling it reads as one ordinary list; a skin that
//! animates it shows the copy (`.li-marquee-track[hidden] { display: flex }`) for a seamless
//! loop and keeps it hidden under reduced motion. Blank items are dropped; empty = nothing.
use super::super::url::esc;

/// Most items in one ribbon; more are cut.
pub const MARQUEE_MAX_ITEMS: usize = 16;
/// Longest item in chars; the content block refuses longer ones.
pub const MARQUEE_MAX_ITEM: usize = 80;

/// The ribbon markup for `items`.
pub fn marquee_html(items: &[String]) -> String {
    let li: String = items
        .iter()
        .map(|i| i.trim())
        .filter(|i| !i.is_empty())
        .take(MARQUEE_MAX_ITEMS)
        .map(|i| format!("<li>{}</li>", esc(i)))
        .collect();
    if li.is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"li-marquee\"><ul class=\"li-marquee-track\">{li}</ul>\
         <ul class=\"li-marquee-track\" aria-hidden=\"true\" hidden>{li}</ul></div>"
    )
}
