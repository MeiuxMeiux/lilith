//! Notify jobs: test mode holds, empty digests stay home, the weekly note, reminders once.

use crate::common;
mod notify_fx;
use mail::notify;

use common::{block_on, NOW};
use mail::send::{drain, testmode, Limits};
use notify::digest::{self, Digest};
use notify::remind::{self, Offsets, Upcoming};
use notify::{progress, Role};
use notify_fx::{fx, log, outbox, who, FROM};

const H: i64 = 3600 * 1000;
const P: (&str, &str) = (FROM, "Nocturne");

fn day(counts: &[(&str, i64)]) -> Digest {
    Digest {
        day: "2026-12-09".into(),
        counts: counts.iter().map(|(l, n)| (l.to_string(), *n)).collect(),
        lists: vec![("certificates expiring".into(), Vec::new())],
    }
}

#[test]
fn test_mode_holds_every_non_allowlisted_notice() {
    let fx = fx();
    let ctx = fx.ctx();
    let allow = vec!["ada@nocturne.example".to_string()];
    testmode::set(&ctx, ("owner", true), Some(true), Some(&allow), NOW)
        .unwrap()
        .unwrap();
    let staff = [
        who("ada", Role::Staff, false),
        who("bo", Role::Staff, false),
    ];
    let t = digest::send(
        &ctx,
        &fx.sealer,
        P,
        &day(&[("seats booked", 12)]),
        &staff,
        NOW,
    );
    assert_eq!(t.unwrap().queued, 2);
    let up = Upcoming {
        booking: "booking-41".into(),
        start_ms: NOW + 47 * H,
        subject: "Nocturne run 7 is in two days".into(),
        body: "Meet at the north gate at 09:00.".into(),
        to: vec![who("cy", Role::Customer, true)],
    };
    remind::run(&ctx, &fx.sealer, FROM, &Offsets::default(), &[up], NOW).unwrap();
    let d = block_on(drain(&ctx, &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!((d.sent, d.held), (1, 2), "{d:?}");
    let held: Vec<_> = outbox(&fx).into_iter().filter(|r| r.0 == "held").collect();
    assert!(held.iter().all(|r| r.1.as_deref() == Some(testmode::HELD)));
    assert_eq!(fx.egress.seen.lock().unwrap().len(), 1);
}

#[test]
fn a_digest_with_nothing_to_say_is_not_sent() {
    let fx = fx();
    let ctx = fx.ctx();
    let staff = [who("ada", Role::Staff, false)];
    let quiet = day(&[("seats booked", 0), ("on hold", 0)]);
    assert!(quiet.is_empty());
    let t = digest::send(&ctx, &fx.sealer, P, &quiet, &staff, NOW).unwrap();
    assert_eq!(t.queued, 0);
    assert!(outbox(&fx).is_empty());
    assert_eq!(log(&fx)[0].1.as_deref(), Some("nothing to say"));
    let busy = day(&[("seats booked", 0), ("waitlist", 3)]);
    assert!(busy.text().contains("waitlist: 3") && !busy.text().contains("seats booked"));
}

#[test]
fn a_digest_goes_to_staff_who_want_it_once_per_day() {
    let fx = fx();
    let ctx = fx.ctx();
    let to = [
        who("ada", Role::Staff, false),
        who("cy", Role::Customer, false),
    ];
    let d = day(&[("seats booked", 12)]);
    let t = digest::send(&ctx, &fx.sealer, P, &d, &to, NOW).unwrap();
    assert_eq!((t.queued, t.off), (1, 1));
    let again = digest::send(&ctx, &fx.sealer, P, &d, &to, NOW + H).unwrap();
    assert_eq!((again.queued, again.repeat), (0, 2));
    assert_eq!(outbox(&fx).len(), 1);
}

#[test]
fn the_weekly_note_is_owner_written_and_app_sent() {
    let fx = fx();
    let ctx = fx.ctx();
    let staff = [who("ada", Role::Staff, false)];
    let none = progress::send(&ctx, &fx.sealer, P, "2026-W50", &staff, NOW).unwrap();
    assert_eq!(none.queued, 0);
    assert!(outbox(&fx).is_empty());
    let w = |owner, body| progress::write(&ctx, ("ada", owner), "2026-W51", body, NOW).unwrap();
    assert_eq!(w(false, "Shipped"), Err(progress::Refused::NotOwner));
    assert_eq!(w(true, "   "), Err(progress::Refused::Empty));
    assert_eq!(w(true, "Shipped: the run board. Next: reminders."), Ok(()));
    let t = progress::send(&ctx, &fx.sealer, P, "2026-W51", &staff, NOW).unwrap();
    assert_eq!(t.queued, 1);
}

#[test]
fn reminders_fire_once_across_restarts_and_skip_superseded_offsets() {
    let fx = fx();
    let up = |start| Upcoming {
        booking: "booking-41".into(),
        start_ms: start,
        subject: "Nocturne run 7 reminder".into(),
        body: "Meet at the north gate. Still missing: waiver.".into(),
        to: vec![who("cy", Role::Customer, true)],
    };
    let start = NOW + 72 * H;
    let off = Offsets::default();
    let run = |now| remind::run(&fx.ctx(), &fx.sealer, FROM, &off, &[up(start)], now).unwrap();
    assert_eq!(run(NOW).queued, 0, "not due yet");
    assert_eq!(run(start - 47 * H).queued, 1, "T-48 h");
    assert_eq!(run(start - 46 * H).queued, 0, "same key: no repeat");
    assert_eq!(run(start - H).queued, 1, "T-2 h");
    assert_eq!(run(start - H / 2).queued, 0);
    assert_eq!(run(start + H).queued, 0, "past start");
    assert_eq!(outbox(&fx).len(), 2);
    // A job that was down until T-1 h sends only the nearest reminder.
    let late = up(NOW + H);
    let t = remind::run(
        &fx.ctx(),
        &fx.sealer,
        FROM,
        &off,
        &[Upcoming {
            booking: "booking-42".into(),
            ..late
        }],
        NOW,
    );
    assert_eq!(t.unwrap().queued, 1);
    let sup = log(&fx)
        .into_iter()
        .filter(|r| r.1.as_deref() == Some("a nearer reminder was due"));
    assert_eq!(sup.count(), 1);
}
