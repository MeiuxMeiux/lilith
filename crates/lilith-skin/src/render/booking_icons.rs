//! Line icons for the booking form's choice chips (DS-112), opt-in per block
//! (`icons = true`). Inline SVG (24 grid, stroke 1.5, round caps, `currentColor`), so no
//! asset route and no CSP change; `aria-hidden`, the chip's words stay its name. A choice
//! gets an icon by a keyword in its words (case-insensitive); anything else gets none.

/// (keywords, inner SVG) in match order: the first keyword found in the choice wins.
const ICONS: &[(&[&str], &str)] = &[
    (
        &["club", "dj set", "night"],
        "<circle cx=\"12\" cy=\"12\" r=\"9\"/><circle cx=\"12\" cy=\"12\" r=\"2.5\"/><path d=\"M12 6a6 6 0 0 1 6 6\"/>",
    ),
    (
        &["wedding", "engagement"],
        "<circle cx=\"9\" cy=\"14\" r=\"5\"/><circle cx=\"15\" cy=\"14\" r=\"5\"/><path d=\"M10.5 5 12 3l1.5 2L12 7z\"/>",
    ),
    (
        &["party", "birthday", "celebration"],
        "<path d=\"M5 4h14l-7 8z\"/><path d=\"M12 12v7\"/><path d=\"M8 20h8\"/>",
    ),
    (
        &["corporate", "business", "company", "conference"],
        "<rect x=\"3\" y=\"7\" width=\"18\" height=\"13\" rx=\"2\"/><path d=\"M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2\"/><path d=\"M3 13h18\"/>",
    ),
    (
        &["radio", "mix", "podcast", "stream"],
        "<rect x=\"9\" y=\"3\" width=\"6\" height=\"11\" rx=\"3\"/><path d=\"M5 11a7 7 0 0 0 14 0\"/><path d=\"M12 18v3\"/>",
    ),
    (
        &["other", "something else"],
        "<path d=\"M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6\"/>",
    ),
];

/// The inline icon for `choice`, or "" when none matches.
pub(super) fn icon(choice: &str) -> String {
    let c = choice.to_lowercase();
    ICONS
        .iter()
        .find(|(keys, _)| keys.iter().any(|k| c.contains(k)))
        .map_or_else(String::new, |(_, inner)| {
            format!("<svg class=\"li-book-chip-icon\" viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" focusable=\"false\">{inner}</svg>")
        })
}
