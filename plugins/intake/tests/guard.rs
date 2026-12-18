//! Database-level guards: an overlapping booking row is refused by the trigger even when
//! app code is bypassed; only an inquiry's status may change; nothing is deleted. Also:
//! the bot verdict decides the first status, and bad input is refused typed.

mod common;

use common::{local, rig, DAY};
use lilith_anansi::Verdict;
use lilith_plugin_intake::{IntakeError, NewInquiry, Status};

#[test]
fn overlapping_insert_is_refused_without_app_code() {
    let r = rig();
    let a = r.quoted(7 * DAY);
    let booked = r.intake.book(a, local(2026, 11, 23, 10, 0)).unwrap();
    let b = r.quoted(7 * DAY);
    let qb = r.intake.latest_quote(b).unwrap().unwrap().id;
    let raw = |start: i64, end: i64| {
        r.store.write(|t| {
            t.execute(
                "INSERT INTO intake_bookings
                 (id, inquiry_id, quote_id, start_ms, end_ms, day, tz, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, '2026-11-23', 'UTC', 0)",
                (lilith_store::Ulid::new(), b, qb, start, end),
            )
        })
    };
    let s = booked.start_ms;
    for (start, end) in [(s, s + 1), (s - 1, s + 1), (s + 60_000, s + 120_000)] {
        let e = raw(start, end).unwrap_err();
        assert!(e.to_string().contains("overlaps"), "{e}");
    }
    // Back to back is fine: [start, end) intervals.
    raw(booked.end_ms, booked.end_ms + 1).unwrap();
    for sql in [
        "UPDATE intake_bookings SET start_ms = 0",
        "DELETE FROM intake_bookings WHERE start_ms > 0",
    ] {
        let e = r
            .store
            .write(|t| t.execute(sql, []))
            .unwrap_err()
            .to_string();
        assert!(e.contains("intake"), "{sql}: {e}");
    }
}

#[test]
fn only_status_moves_and_nothing_is_deleted() {
    let r = rig();
    let id = r.quoted(7 * DAY);
    r.intake.book(id, local(2026, 11, 23, 10, 0)).unwrap();
    for sql in [
        "UPDATE intake_inquiries SET contact = 'x'",
        "UPDATE intake_inquiries SET flagged = 1",
        "DELETE FROM intake_inquiries WHERE created_ms > 0",
        "UPDATE intake_events SET to_s = 'closed'",
        "DELETE FROM intake_events WHERE seq > 0",
        "DELETE FROM intake_projects WHERE created_ms >= 0",
    ] {
        let e = r
            .store
            .write(|t| t.execute(sql, []))
            .unwrap_err()
            .to_string();
        assert!(e.contains("intake"), "{sql}: {e}");
    }
    assert_eq!(
        r.intake.inquiry(id).unwrap().contact,
        "ada@nocturne.example"
    );
}

#[test]
fn verdict_sets_first_status_and_input_is_checked() {
    let r = rig();
    let n = NewInquiry {
        contact: "bo@nocturne.example",
        need: "Nocturne theme pack",
        source: "",
    };
    let cases = [
        (Verdict::Ham, Status::New, false),
        (Verdict::Suspect, Status::New, true),
        (Verdict::Spam, Status::Spam, true),
        (Verdict::Tarpit, Status::Spam, true),
    ];
    for (v, status, flagged) in cases {
        let i = r.intake.inquiry(r.intake.submit(&n, v).unwrap()).unwrap();
        assert_eq!((i.status, i.flagged), (status, flagged), "{v:?}");
        assert_eq!(r.intake.events(i.id).unwrap()[0].to, status.as_str());
    }
    let long = "n".repeat(4001);
    for bad in [
        NewInquiry {
            contact: " ",
            ..n.clone()
        },
        NewInquiry {
            need: &long,
            ..n.clone()
        },
        NewInquiry {
            contact: "a\0b",
            ..n.clone()
        },
    ] {
        let e = r.intake.submit(&bad, Verdict::Ham).unwrap_err();
        assert!(matches!(e, IntakeError::Invalid(_)), "{e}");
    }
}
