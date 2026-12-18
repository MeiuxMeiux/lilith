//! BK-08: reminders 24 h / 2 h (nearest open window, once each, never late), S8 (a
//! 15-minute hold not confirmed expires on time, frees the date, the requester is
//! mailed once), product templates and the owner's digest.

mod request_rig;

use lilith_plugin_intake::engine::remind::{digest, due, fill, template, DigestItem, REMIND};
use lilith_plugin_intake::engine::zone::zone;
use lilith_plugin_intake::request::{ReqAction as A, ReqMove};
use request_rig::{act, ask, local, on, status, HOUR, NOW};

const D1: (i16, i8, i8) = (2026, 12, 4);
const H: [u32; 2] = [24, 2];

#[test]
fn due_takes_the_nearest_open_window_once() {
    let s = 100 * HOUR;
    assert_eq!(due(s, &H, s - 25 * HOUR, &[]), None);
    assert_eq!(due(s, &H, s - 24 * HOUR, &[]), Some(24));
    assert_eq!(due(s, &H, s - 3 * HOUR, &[24]), None);
    assert_eq!(due(s, &H, s - 2 * HOUR, &[24]), Some(2));
    assert_eq!(
        due(s, &H, s - HOUR, &[]),
        Some(2),
        "a missed 24 h is not sent late"
    );
    assert_eq!(due(s, &H, s, &[]), None, "never after the start");
}

#[test]
fn reminders_go_out_once_per_window() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Accept, false).unwrap();
    let start = local(2026, 12, 4, 20, 0);
    r.advance(start - 24 * HOUR - NOW);
    let n = r.intake.reminders_due(&H).unwrap();
    assert_eq!(n.len(), 1);
    assert_eq!((n[0].kind, n[0].hours), ("remind", 24));
    assert!(r.intake.mark_reminded(&n[0]).unwrap());
    assert!(!r.intake.mark_reminded(&n[0]).unwrap(), "claimed once");
    assert!(r.intake.reminders_due(&H).unwrap().is_empty());
    r.advance(22 * HOUR);
    let n = r.intake.reminders_due(&H).unwrap();
    assert_eq!((n[0].kind, n[0].hours), ("remind", 2));
    assert_eq!(n[0].request.email, "a@nocturne.example");
}

#[test]
fn s8_short_hold_expires_frees_the_date_and_mails_once() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    let m = ReqMove {
        actor: "nocturne-admin",
        hold_minutes: Some(15),
        ..ReqMove::default()
    };
    r.intake.act_request(&a, A::Hold, &m).unwrap();
    r.advance(15 * 60_000 - 1);
    assert!(r.intake.reminders_due(&H).unwrap().is_empty());
    assert_eq!(status(&r, &a), "held");
    r.advance(1);
    let n = r.intake.reminders_due(&H).unwrap();
    assert_eq!(status(&r, &a), "expired");
    assert_eq!((n.len(), n[0].kind), (1, "expired"));
    assert!(
        ask(&r, "b@nocturne.example", D1).is_ok(),
        "the date is free"
    );
    assert!(r.intake.mark_reminded(&n[0]).unwrap());
    assert!(
        r.intake.reminders_due(&H).unwrap().is_empty(),
        "mailed once"
    );
    let bad = ReqMove {
        hold_minutes: Some(0),
        ..m
    };
    let b = ask(&r, "c@nocturne.example", (2026, 12, 9)).unwrap();
    assert!(r.intake.act_request(&b, A::Hold, &bad).is_err());
}

#[test]
fn templates_fill_and_products_override() {
    let vars = [
        ("name", "Ada"),
        ("what", "your set"),
        ("when", "tomorrow\nBcc: x"),
    ];
    let m = fill(template("remind", None), &vars);
    assert_eq!(
        m.subject, "Reminder: your set tomorrow Bcc: x",
        "no newline in subject"
    );
    assert!(m.body.starts_with("Hi Ada,"));
    assert!(m.body.contains("{venue_time}"), "unknown keys stay");
    let own = "subject: See you {when}\nBring {name}'s ticket.";
    assert_eq!(template("remind", Some(own)), own);
    assert_eq!(template("remind", Some("  ")), REMIND);
    let m = fill(own, &[("name", "{when}"), ("when", "Friday")]);
    assert_eq!(
        m.body, "Bring {when}'s ticket.",
        "values never expand again"
    );
}

#[test]
fn digest_lists_the_day_in_venue_time() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Accept, false).unwrap();
    let items = r.intake.digest_items("2026-12-04").unwrap();
    assert_eq!(items.len(), 1);
    let ny = zone("America/New_York").unwrap();
    let m = digest("2026-12-04", &items, &ny, template("digest", None)).unwrap();
    assert_eq!(m.subject, "Bookings for 2026-12-04: 1");
    assert!(
        m.body.contains("20:00  Ada Nocturne  (accepted)"),
        "{}",
        m.body
    );
    let none: [DigestItem; 0] = [];
    assert!(digest("x", &none, &ny, template("digest", None))
        .unwrap()
        .body
        .contains("Nothing booked."));
}
