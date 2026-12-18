//! Notify: per-user switches, role defaults, locked kinds, notify-all idempotency.

use crate::common;
mod notify_fx;
use mail::notify;

use common::NOW;
use notify::prefs::{self, Refused};
use notify::{notify_all, Kind, Notice, Role};
use notify_fx::{fx, outbox, who, FROM};

fn notice(kind: Kind, reference: &str) -> Notice {
    Notice {
        kind,
        reference: reference.into(),
        subject: "Nocturne run 7: meeting point moved".into(),
        text: "The meeting point for run 7 is now the north gate.".into(),
        html: None,
    }
}

#[test]
fn role_defaults_apply_without_a_row() {
    let fx = fx();
    let ctx = fx.ctx();
    let staff = prefs::get(&ctx, ("ada", Role::Staff), Kind::DigestDaily, false).unwrap();
    assert!(staff.on && !staff.locked);
    assert_eq!(staff.at_min, Some(18 * 60));
    let cust = ("cy", Role::Customer);
    assert!(!prefs::wants(&ctx, cust, Kind::DigestDaily, false).unwrap());
    assert!(!prefs::wants(&ctx, cust, Kind::ProgressWeekly, false).unwrap());
    assert!(prefs::wants(&ctx, cust, Kind::Reminder, false).unwrap());
    assert!(!prefs::wants(&ctx, ("ada", Role::Staff), Kind::Reminder, false).unwrap());
    assert_eq!(prefs::list(&ctx, cust, false).unwrap().len(), 8);
}

#[test]
fn a_switch_persists_and_moves_the_digest_time() {
    let fx = fx();
    let ctx = fx.ctx();
    let ada = ("ada", Role::Staff);
    let p = prefs::set(
        &ctx,
        ada,
        Kind::DigestDaily,
        (true, Some(7 * 60)),
        false,
        NOW,
    );
    assert_eq!(p.unwrap().unwrap().at_min, Some(420));
    prefs::set(&ctx, ada, Kind::Payment, (false, None), false, NOW)
        .unwrap()
        .unwrap();
    assert!(!prefs::wants(&ctx, ada, Kind::Payment, false).unwrap());
    // Turning the digest off keeps the chosen time for when it comes back on.
    prefs::set(&ctx, ada, Kind::DigestDaily, (false, None), false, NOW)
        .unwrap()
        .unwrap();
    let back = prefs::set(&ctx, ada, Kind::DigestDaily, (true, None), false, NOW);
    assert_eq!(back.unwrap().unwrap().at_min, Some(420));
    let bad = prefs::set(&ctx, ada, Kind::DigestDaily, (true, Some(1440)), false, NOW);
    assert_eq!(bad.unwrap(), Err(Refused::BadTime));
}

#[test]
fn pickup_change_cannot_be_switched_off_while_a_booking_is_affected() {
    let fx = fx();
    let ctx = fx.ctx();
    let cy = ("cy", Role::Customer);
    let off = prefs::set(&ctx, cy, Kind::PickupChange, (false, None), true, NOW).unwrap();
    assert_eq!(off, Err(Refused::Locked));
    let p = prefs::get(&ctx, cy, Kind::PickupChange, true).unwrap();
    assert!(p.on && p.locked);
    // With nothing affected the switch works; an affected booking still overrides it.
    prefs::set(&ctx, cy, Kind::PickupChange, (false, None), false, NOW)
        .unwrap()
        .unwrap();
    assert!(!prefs::wants(&ctx, cy, Kind::PickupChange, false).unwrap());
    let to = [
        who("cy", Role::Customer, true),
        who("dee", Role::Customer, false),
    ];
    prefs::set(
        &ctx,
        ("dee", Role::Customer),
        Kind::PickupChange,
        (false, None),
        false,
        NOW,
    )
    .unwrap()
    .unwrap();
    let t = notify_all(
        &ctx,
        &fx.sealer,
        FROM,
        &notice(Kind::PickupChange, "run-7"),
        &to,
        NOW,
    );
    let t = t.unwrap();
    assert_eq!((t.queued, t.off), (1, 1), "{t:?}");
    // Other kinds never lock.
    let pay = prefs::set(&ctx, cy, Kind::Payment, (false, None), true, NOW).unwrap();
    assert!(pay.is_ok());
}

#[test]
fn notify_all_queues_once_per_recipient_across_reruns() {
    let fx = fx();
    let ctx = fx.ctx();
    let to = [
        who("cy", Role::Customer, true),
        who("dee", Role::Customer, true),
        who("ada", Role::Staff, false),
    ];
    let n = notice(Kind::BookingNew, "booking-41");
    let a = notify_all(&ctx, &fx.sealer, FROM, &n, &to, NOW).unwrap();
    assert_eq!((a.queued, a.off, a.repeat), (3, 0, 0));
    let b = notify_all(&ctx, &fx.sealer, FROM, &n, &to, NOW + 1).unwrap();
    assert_eq!((b.queued, b.repeat), (0, 3));
    let rows = outbox(&fx);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.0 == "queued"));
    // The address is sealed: no plaintext recipient in the outbox.
    let plain: Vec<(String,)> = fx
        .store
        .read(|c| c.all("SELECT to_addr FROM mail_outbox", []))
        .unwrap();
    assert!(plain.iter().all(|r| r.0.is_empty()));
}
