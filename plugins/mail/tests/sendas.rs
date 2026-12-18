//! Send-as: test mode holds every non-allowlisted recipient before egress (owner-only,
//! logged), replies go out from the address with threading headers, system From setting.

use crate::common;
mod sendas_fx;

use common::{msg, NOW};
use mail::send::{answer, enqueue, from, testmode, Stream};
use sendas_fx::*;

#[test]
fn test_mode_holds_mail_and_egress_sees_nothing() {
    let fx = fx();
    test_mode(&fx, true);
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("sys-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let d = run(&fx);
    assert_eq!((d.held, d.sent), (1, 0), "{d:?}");
    assert!(
        fx.egress.seen.lock().unwrap().is_empty(),
        "no Postmark call for held mail"
    );
    assert_eq!(outbox(&fx)[0], ("held".into(), Some(testmode::HELD.into())));
    // An allowlisted recipient still goes out (case-insensitive match).
    let mut m = msg("sys-2", Stream::Transactional);
    m.to = ALLOWED.to_uppercase();
    enqueue(&fx.ctx(), &fx.sealer, &m, NOW).unwrap();
    assert_eq!(run(&fx).sent, 1);
    assert_eq!(fx.egress.seen.lock().unwrap().len(), 1);
    // Held rows are never retried by a later drain.
    assert_eq!(run(&fx).sent, 0);
    assert_eq!(outbox(&fx)[0].0, "held");
}

#[test]
fn only_the_owner_changes_test_mode_and_each_change_is_logged() {
    let fx = fx();
    let allow = vec![ALLOWED.to_string()];
    let r = testmode::set(&fx.ctx(), ("admin-2", false), Some(true), Some(&allow), NOW).unwrap();
    assert_eq!(r, Err(testmode::Refused::NotOwner));
    assert!(!testmode::state(&fx.ctx()).unwrap().on);
    let bad = vec!["Not An Address".to_string()];
    let r = testmode::set(&fx.ctx(), OWNER, Some(true), Some(&bad), NOW).unwrap();
    assert!(matches!(r, Err(testmode::Refused::BadAddress(_))));
    let st = testmode::set(&fx.ctx(), OWNER, Some(true), Some(&allow), NOW)
        .unwrap()
        .unwrap();
    assert!(st.on && st.allows(ALLOWED) && st.holds("reader@nocturne.example"));
    let log: Vec<(String, String)> =
        rows(&fx, "SELECT actor, key FROM mail_settings_log ORDER BY id");
    let want = [("owner-1", testmode::MODE), ("owner-1", testmode::ALLOW)];
    assert_eq!(log, want.map(|(a, k)| (a.to_string(), k.to_string())));
}

#[test]
fn seed_turns_test_mode_on_once_and_never_overrides_the_owner() {
    let fx = fx();
    let allow = vec![ALLOWED.to_string()];
    testmode::seed(&fx.ctx(), &allow, NOW).unwrap();
    assert!(testmode::state(&fx.ctx()).unwrap().on);
    testmode::set(&fx.ctx(), OWNER, Some(false), None, NOW)
        .unwrap()
        .unwrap();
    testmode::seed(&fx.ctx(), &allow, NOW).unwrap();
    assert!(
        !testmode::state(&fx.ctx()).unwrap().on,
        "seed only fills absent keys"
    );
}

#[test]
fn reply_goes_from_the_address_with_threading_headers() {
    let fx = fx();
    post(&fx, &fixture("first.json"), 0);
    let tid: Vec<(i64,)> = rows(&fx, "SELECT id FROM mail_threads");
    let q = answer::reply(
        &fx.ctx(),
        &fx.sealer,
        ("admin-1", tid[0].0),
        ("r1", "See you then."),
        NOW,
    )
    .unwrap()
    .unwrap();
    assert!(q.created);
    assert_eq!(run(&fx).sent, 1);
    let b = sent(&fx, 0);
    assert_eq!(b["From"], "\"Bookings\" <bookings@nocturne.example>");
    assert_eq!(b["To"], "fan@listener.example");
    assert_eq!(b["Subject"], "Re: Booking for March");
    assert_eq!(b["TextBody"], "See you then.\n\n-- \nNocturne bookings");
    let hs = b["Headers"].to_string();
    assert!(
        hs.contains("\"In-Reply-To\"") && hs.contains("<a1@listener.example>"),
        "{hs}"
    );
    assert!(hs.contains("\"References\""), "{hs}");
    let out: Vec<(String, String)> = rows(
        &fx,
        "SELECT direction, in_reply_to FROM mail_messages ORDER BY id",
    );
    assert_eq!(out[1], ("out".into(), "<a1@listener.example>".into()));
    assert_eq!(
        from::references("<z@x> <a@x>", "<b@x>"),
        "<z@x> <a@x> <b@x>"
    );
}

#[test]
fn reply_is_scoped_per_address() {
    let fx = fx();
    post(&fx, &fixture("first.json"), 0);
    let press: Vec<(i64,)> = rows(
        &fx,
        "SELECT id FROM mail_addresses WHERE local_part = 'press'",
    );
    mail::boxes::scope::grant(&fx.ctx(), "support-1", "mail.reply", press[0].0, NOW).unwrap();
    let tid: Vec<(i64,)> = rows(&fx, "SELECT id FROM mail_threads");
    let r = answer::reply(
        &fx.ctx(),
        &fx.sealer,
        ("support-1", tid[0].0),
        ("r2", "hi"),
        NOW,
    )
    .unwrap();
    assert_eq!(r, Err(answer::Refused::Scope));
    let r = answer::compose(
        &fx.ctx(),
        &fx.sealer,
        ("support-1", press[0].0),
        ("fan@listener.example", "Hello"),
        ("c1", "News"),
        NOW,
    )
    .unwrap();
    assert!(r.is_ok());
    assert!(outbox(&fx).len() == 1, "only the compose was queued");
}
