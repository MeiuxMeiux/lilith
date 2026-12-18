//! `quote_card` block: lowers to the skin card, bad numbers become the placeholder, the card
//! renders its price line, search words and portable Markdown carry the facts.
use lilith_plugin_content::blocks::{lower_all, quote_card, SkinBlock as S, PLACEHOLDER};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

fn card() -> Value {
    json!({"kind": "quote_card", "title": "Charter the bus", "rate_cents": 15000, "min_hours": 4, "max_hours": 18, "gratuity_bps": 2000, "note": "18 passengers max"})
}

#[test]
fn lowers_and_renders_the_minimum_line() {
    let cfg = RenderCfg::default();
    assert!(matches!(
        lower_all(&[card()], &cfg).remove(0),
        S::QuoteCard(_)
    ));
    let h = render(&[card()], &cfg);
    for s in [
        "$150</strong> an hour",
        "4-hour minimum",
        "plus 20% gratuity",
        "4 hours: $600 + $120 gratuity = $720",
        "data-island=\"quote\"",
        "18 passengers max",
    ] {
        assert!(h.contains(s), "{s}");
    }
}

#[test]
fn bad_numbers_are_the_placeholder() {
    for (k, v) in [
        ("rate_cents", json!(0)),
        ("min_hours", json!(0)),
        ("max_hours", json!(25)),
        ("gratuity_bps", json!(10001)),
        ("unit", json!("day")),
    ] {
        let mut c = card();
        c[k] = v;
        assert_eq!(
            lower_all(&[c], &RenderCfg::default()).remove(0),
            S::Paragraph {
                text: PLACEHOLDER.into()
            },
            "{k}"
        );
    }
}

#[test]
fn words_and_markdown_carry_the_facts() {
    let q: quote_card::QuoteCard = serde_json::from_value(card()).unwrap();
    let w = quote_card::words(&q).join(" ");
    assert!(w.contains("Charter the bus") && w.contains("$720"));
    let m = quote_card::markdown(&q);
    assert!(
        m.starts_with("## Charter the bus") && m.contains("minimum") && m.contains("$720"),
        "{m}"
    );
}
