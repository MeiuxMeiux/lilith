//! Anchors (feedback kit): a checked pin per ticket, newest wins, every pin logged.
use crate::common;
use common::*;
use lilith_plugin_tickets::{Anchor, Error};

fn spot() -> Anchor {
    Anchor {
        x_pct: 12.5,
        y_pct: 80.0,
        selector: "main > section#mixes .card:nth-child(2)".into(),
        viewport: "390x844".into(),
        skin: "nocturne-dark".into(),
    }
}

#[test]
fn pins_and_newest_wins_with_an_event_each() {
    let b = book("anchor-pin");
    let t = b.create(&new_ticket()).unwrap();
    assert_eq!(b.anchor(&t.id).unwrap(), None);
    b.pin(&t.id, &spot(), "staff:1").unwrap();
    let mut moved = spot();
    moved.x_pct = 50.0;
    b.pin(&t.id, &moved, "staff:1").unwrap();
    assert_eq!(b.anchor(&t.id).unwrap(), Some(moved));
    let ev = b.events(&t.id).unwrap();
    assert_eq!(ev.iter().filter(|e| e.kind == "anchored").count(), 2);
    assert_eq!(ev.last().unwrap().detail, "50.00,80.00");
}

#[test]
fn refuses_bad_fields_and_unknown_tickets() {
    let b = book("anchor-bad");
    let t = b.create(&new_ticket()).unwrap();
    let cases: [fn(&mut Anchor); 7] = [
        |a| a.x_pct = 100.5,
        |a| a.y_pct = f64::NAN,
        |a| a.selector = "div{color:red}".into(),
        |a| a.selector = "<script>".into(),
        |a| a.viewport = "390x0".into(),
        |a| a.viewport = "huge".into(),
        |a| a.skin = "Night Mode".into(),
    ];
    for f in cases {
        let mut a = spot();
        f(&mut a);
        assert!(
            matches!(b.pin(&t.id, &a, "x"), Err(Error::BadAnchor(_))),
            "{a:?}"
        );
    }
    let mut long = spot();
    long.selector = "a".repeat(301);
    assert_eq!(b.pin(&t.id, &long, "x").unwrap_err().code(), "too_long");
    assert!(matches!(
        b.pin("nope", &spot(), "x"),
        Err(Error::NoTicket(_))
    ));
    assert_eq!(b.anchor(&t.id).unwrap(), None);
}

#[test]
fn from_fields_is_none_without_a_position_and_checked_with_one() {
    let none = Anchor::from_fields(|_| None).unwrap();
    assert!(none.is_none());
    let got = Anchor::from_fields(|k| match k {
        "x_pct" => Some("12.5"),
        "y_pct" => Some(" 80 "),
        "selector" => Some("main > section#mixes .card:nth-child(2)"),
        "viewport" => Some("390x844"),
        "skin" => Some("nocturne-dark"),
        _ => None,
    });
    assert_eq!(got.unwrap(), Some(spot()));
    let bad = Anchor::from_fields(|k| (k == "x_pct").then_some("7"));
    assert_eq!(bad.unwrap_err().code(), "bad_anchor");
}
