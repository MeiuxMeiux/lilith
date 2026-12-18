//! DD-43 `Marquee`: a plain list plus a hidden aria-hidden copy; escaped; blank items dropped,
//! capped at MARQUEE_MAX_ITEMS; nothing at all when empty.
use lilith_skin::render::{Block, MARQUEE_MAX_ITEMS};

fn m(items: &[&str]) -> String {
    Block::Marquee {
        items: items.iter().map(|s| s.to_string()).collect(),
    }
    .html()
}

#[test]
fn renders_a_list_and_a_hidden_copy() {
    let h = m(&["Birthdays", "Prom"]);
    let track = "<li>Birthdays</li><li>Prom</li>";
    assert!(
        h.starts_with("<div class=\"li-marquee\"><ul class=\"li-marquee-track\">"),
        "{h}"
    );
    assert_eq!(h.matches(track).count(), 2, "{h}");
    assert!(h.contains("<ul class=\"li-marquee-track\" aria-hidden=\"true\" hidden>"));
    assert!(!h.contains("role="), "no ARIA region noise: {h}");
}

#[test]
fn escapes_drops_blanks_and_caps() {
    let h = m(&["<b>x</b>", "  ", "a&b"]);
    assert!(
        h.contains("<li>&lt;b&gt;x&lt;/b&gt;</li><li>a&amp;b</li></ul>"),
        "{h}"
    );
    assert!(!h.contains("<b>"));
    let many: Vec<String> = (0..40).map(|i| format!("w{i}")).collect();
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    let h = m(&refs);
    assert_eq!(h.matches("<li>").count(), 2 * MARQUEE_MAX_ITEMS);
    assert_eq!(m(&[]), "");
    assert_eq!(m(&[" ", ""]), "");
}
