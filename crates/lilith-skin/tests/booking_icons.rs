//! DS-112: line icons on the booking form's choice chips, opt-in per block.
use lilith_skin::render::booking::{BookField, BookingForm};

const ICON: &str = "<svg class=\"li-book-chip-icon\"";

fn chip<'a>(h: &'a str, value: &str) -> &'a str {
    let at = h.find(&format!("value=\"{value}\">")).expect("chip");
    &h[at..at + h[at..].find("</button>").unwrap()]
}

#[test]
fn off_by_default_so_old_pages_render_the_same() {
    let h = BookingForm::default().html();
    assert!(!h.contains(ICON));
    let toml: BookingForm = serde_json::from_str("{}").unwrap();
    assert!(!toml.icons);
    assert!(!serde_json::to_string(&toml).unwrap().contains("icons"));
}

#[test]
fn every_default_event_kind_gets_an_icon_and_keeps_its_words() {
    let b = BookingForm {
        icons: true,
        ..Default::default()
    };
    let h = b.html();
    let kinds = [
        "Club night",
        "Private party",
        "Wedding",
        "Corporate",
        "Radio or guest mix",
        "Other",
    ];
    for k in kinds {
        let c = chip(&h, k);
        assert!(c.contains(ICON), "{k} has an icon");
        assert!(
            c.contains("aria-hidden=\"true\"") && c.ends_with(k),
            "{k}: icon hidden, words stay the name"
        );
    }
    // distinct shapes for the six kinds
    let mut shapes: Vec<&str> = kinds
        .iter()
        .map(|k| chip(&h, k))
        .map(|c| &c[c.find(ICON).unwrap()..])
        .collect();
    shapes.sort();
    shapes.dedup();
    assert_eq!(shapes.len(), 6);
    // the other choice fields have no matching words, so no icon and no inline style/script
    assert!(!chip(&h, "Indoor").contains(ICON) && !chip(&h, "Yes").contains(ICON));
    assert!(!h.contains("style=") && !h.contains("<script"));
}

#[test]
fn overridden_choices_match_by_keyword_and_stay_escaped() {
    let b = BookingForm {
        icons: true,
        fields: vec![BookField {
            key: "kind".into(),
            on: true,
            label: None,
            choices: Some(vec![
                "Birthday <bash>".into(),
                "Livestream".into(),
                "Bar mitzvah".into(),
            ]),
        }],
        ..Default::default()
    };
    let h = b.html();
    assert!(chip(&h, "Birthday &lt;bash&gt;").contains(ICON));
    assert!(chip(&h, "Livestream").contains(ICON));
    assert!(!chip(&h, "Bar mitzvah").contains(ICON));
    assert!(!h.contains("<bash>"));
}
