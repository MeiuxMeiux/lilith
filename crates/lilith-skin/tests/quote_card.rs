//! `quote_card`: integer-cent price math (half-even gratuity), validation, escaped no-JS card.
use lilith_skin::render::quote::{bps_of, money, price, QuoteCard};
use lilith_skin::render::Block;

fn card() -> QuoteCard {
    QuoteCard {
        title: Some("<b>Charter</b>".into()),
        rate_cents: 15000,
        min_hours: 4,
        max_hours: 12,
        gratuity_bps: 2000,
        unit: Some("hour".into()),
        note: Some("a & b".into()),
    }
}

#[test]
fn math_is_exact_cents() {
    assert_eq!(price(15000, 4, 2000), (60000, 12000, 72000)); // $600 + $120 = $720
    assert_eq!(price(15000, 5, 2000), (75000, 15000, 90000)); // $750 + $150 = $900
    assert_eq!(price(1, 1, 0), (1, 0, 1));
}

#[test]
fn gratuity_rounds_half_to_even() {
    assert_eq!(bps_of(25, 2000), 5);
    assert_eq!(bps_of(5, 5000), 2); // 2.5 -> 2
    assert_eq!(bps_of(15, 5000), 8); // 7.5 -> 8
    assert_eq!(bps_of(7, 5000), 4); // 3.5 -> 4
    assert_eq!(bps_of(1, 4999), 0);
    assert_eq!(bps_of(1, 5001), 1);
}

#[test]
fn money_formats() {
    assert_eq!(money(15000), "$150");
    assert_eq!(money(15050), "$150.50");
    assert_eq!(money(123456700), "$1,234,567");
    assert_eq!(money(5), "$0.05");
}

#[test]
fn validation_bounds() {
    assert!(card().ok());
    let bad = |f: &dyn Fn(&mut QuoteCard)| {
        let mut c = card();
        f(&mut c);
        !c.ok()
    };
    assert!(bad(&|c| c.rate_cents = 0) && bad(&|c| c.rate_cents = 10_000_001));
    assert!(bad(&|c| c.min_hours = 0) && bad(&|c| c.min_hours = 13));
    assert!(bad(&|c| c.max_hours = 25) && bad(&|c| c.gratuity_bps = 10_001));
    assert!(bad(&|c| c.unit = Some("day".into())));
    assert!(bad(&|c| c.title = Some("x".repeat(301))) && bad(&|c| c.note = Some("x".repeat(501))));
    assert_eq!(
        QuoteCard {
            rate_cents: 0,
            ..card()
        }
        .html(),
        ""
    );
}

#[test]
fn server_html_is_the_whole_card() {
    let h = card().html();
    for s in [
        "$150</strong> an hour",
        "4-hour minimum",
        "plus 20% gratuity",
        "4 hours: $600 + $120 gratuity = $720",
        "data-island=\"quote\"",
        "data-rate=\"15000\"",
        "data-min=\"4\"",
        "data-max=\"12\"",
        "data-bps=\"2000\"",
        "&lt;b&gt;Charter",
        "a &amp; b",
    ] {
        assert!(h.contains(s), "{s}");
    }
    for bad in [
        "style=",
        "<select",
        "type=\"range\"",
        "type=\"number\"",
        "<b>",
    ] {
        assert!(!h.contains(bad), "{bad}");
    }
    assert!(Block::QuoteCard(card()).has_island());
    assert!(!Block::QuoteCard(QuoteCard::default()).has_island());
}

#[test]
fn json_shape() {
    let j = r#"{"kind":"quote_card","rate_cents":15000,"min_hours":4,"max_hours":18,"gratuity_bps":2000}"#;
    assert!(matches!(serde_json::from_str::<Block>(j), Ok(Block::QuoteCard(q)) if q.ok()));
}
