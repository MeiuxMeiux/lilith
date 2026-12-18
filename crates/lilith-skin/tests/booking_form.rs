//! DS-14 booking form: five steps, required fields never off, budget off by default,
//! labels escaped, no native choice controls, honeypot present, island mount.
use lilith_skin::render::booking::{BookField, BookingForm, BOOK_ACTION};
use lilith_skin::render::Block;

fn f(key: &str, on: bool, label: Option<&str>) -> BookField {
    BookField {
        key: key.into(),
        on,
        label: label.map(Into::into),
        choices: None,
    }
}

#[test]
fn renders_five_steps_and_mounts() {
    let h = BookingForm::default().html();
    for n in 1..=5 {
        assert!(h.contains(&format!("id=\"book-step-{n}\"")), "step {n}");
    }
    assert!(h.contains(&format!("action=\"{BOOK_ACTION}\"")));
    assert!(h.contains("data-island=\"booking\"") && h.contains("name=\"website\""));
    assert!(h.contains("Request sent, not yet confirmed"));
    assert!(!h.contains("name=\"budget\""), "budget off by default");
    for bad in [
        "type=\"checkbox\"",
        "type=\"radio\"",
        "<select",
        "type=\"date\"",
        "type=\"time\"",
        "style=",
    ] {
        assert!(!h.contains(bad), "{bad}");
    }
    assert!(Block::Booking(BookingForm::default()).has_island());
}

#[test]
fn overrides_switch_relabel_and_escape() {
    let b = BookingForm {
        title: Some("<b>Book</b>".into()),
        fields: vec![
            f("budget", true, None),
            f("venue", false, None),
            f("city", true, Some("Town <x>")),
        ],
        ..Default::default()
    };
    let h = b.html();
    assert!(h.contains("name=\"budget\"") && !h.contains("name=\"venue\""));
    assert!(h.contains("Town &lt;x&gt;") && h.contains("&lt;b&gt;Book"));
}

#[test]
fn refuses_bad_overrides() {
    for bad in [
        f("email", false, None),
        f("nope", true, None),
        f("city", true, Some(&"x".repeat(81))),
    ] {
        let b = BookingForm {
            title: None,
            fields: vec![bad],
            ..Default::default()
        };
        assert!(!b.ok() && b.html().is_empty());
    }
}

fn pick(key: &str, ch: Option<Vec<&str>>) -> BookField {
    BookField {
        choices: ch.map(|c| c.into_iter().map(Into::into).collect()),
        ..f(key, true, None)
    }
}

#[test]
fn choices_override_replaces_chips_and_old_json_is_unchanged() {
    let b = BookingForm {
        title: None,
        fields: vec![pick("guests", Some(vec!["Up to 18", "A & B"]))],
        ..Default::default()
    };
    assert!(b.ok());
    let h = b.html();
    assert!(
        h.contains("data-choices=\"Up to 18|A &amp; B\"") && h.contains("value=\"A &amp; B\">")
    );
    assert!(
        !h.contains("50 to 150") && h.contains("Club night"),
        "only guests changes"
    );
    let old: BookField = serde_json::from_str(r#"{"key":"kind"}"#).unwrap();
    assert!(old.choices.is_none() && !serde_json::to_string(&old).unwrap().contains("choices"));
    let new: BookField = serde_json::from_str(r#"{"key":"kind","choices":["A"]}"#).unwrap();
    assert_eq!(new.choices, Some(vec!["A".into()]));
}

#[test]
fn choices_override_is_refused_when_wrong() {
    let bad = |f: BookField| {
        !BookingForm {
            title: None,
            fields: vec![f],
            ..Default::default()
        }
        .ok()
    };
    assert!(
        bad(pick("venue", Some(vec!["x"]))),
        "no choices on a free field"
    );
    assert!(bad(pick("kind", Some(vec![]))));
    assert!(bad(pick("kind", Some(vec![""; 1]))));
    assert!(bad(pick("kind", Some(vec!["a|b"]))));
    assert!(bad(pick("kind", Some(vec!["x".repeat(81).leak() as &str]))));
    assert!(bad(pick("kind", Some((0..13).map(|_| "a").collect()))));
    assert!(!bad(pick("kind", Some((0..12).map(|_| "a").collect()))));
    assert!(!bad(pick("budget", Some(vec!["$150 an hour"]))));
}
