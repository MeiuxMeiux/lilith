//! Forwarding: verified targets only (test mode limits verification to the allowlist),
//! a new message that never spoofs the sender, loop guard and per-thread hourly cap.

use crate::common;
mod sendas_fx;

use common::NOW;
use mail::send::{forward, testmode, verify};
use sendas_fx::*;

fn press(fx: &common::Fx) -> i64 {
    let r: Vec<(i64,)> = rows(
        fx,
        "SELECT id FROM mail_addresses WHERE local_part = 'press'",
    );
    r[0].0
}

fn fwd(fx: &common::Fx) -> forward::Forwarded {
    forward::run(&fx.ctx(), &fx.sealer, NOW).unwrap()
}

#[test]
fn unverified_targets_get_nothing_and_test_mode_limits_verification() {
    let fx = fx();
    test_mode(&fx, true);
    post(
        &fx,
        &to("first.json", "press@nocturne.example", "pm-f-1"),
        0,
    );
    let (_, outside) = verify::add(&fx.ctx(), press(&fx), "friend@elsewhere.example", NOW)
        .unwrap()
        .unwrap();
    let (_, keeper) = verify::add(&fx.ctx(), press(&fx), ALLOWED, NOW)
        .unwrap()
        .unwrap();
    assert_eq!(fwd(&fx).queued, 0, "nothing goes to an unverified target");
    let r = verify::verify(&fx.ctx(), &outside, NOW).unwrap();
    assert_eq!(r, Err(verify::Refused::TestMode));
    assert_eq!(
        verify::verify(&fx.ctx(), "nope", NOW).unwrap(),
        Err(verify::Refused::UnknownToken)
    );
    assert!(verify::verify(&fx.ctx(), &keeper, NOW).unwrap().is_ok());
    assert_eq!(fwd(&fx).queued, 1);
    let bad = verify::add(&fx.ctx(), press(&fx), "a@b@c", NOW).unwrap();
    assert_eq!(bad, Err(verify::Refused::BadTarget));
}

#[test]
fn forward_is_a_new_message_with_reply_to_the_sender_sent_once() {
    let fx = fx();
    post(
        &fx,
        &to("first.json", "press@nocturne.example", "pm-f-2"),
        0,
    );
    let (_, t) = verify::add(&fx.ctx(), press(&fx), ALLOWED, NOW)
        .unwrap()
        .unwrap();
    verify::verify(&fx.ctx(), &t, NOW).unwrap().unwrap();
    assert_eq!(fwd(&fx).queued, 1);
    assert_eq!(
        fwd(&fx),
        forward::Forwarded::default(),
        "each message forwards once"
    );
    assert_eq!(run(&fx).sent, 1);
    let b = sent(&fx, 0);
    assert_eq!(
        b["From"],
        "\"Night Fan via Press\" <press@nocturne.example>"
    );
    assert_eq!(b["ReplyTo"], "\"Night Fan\" <fan@listener.example>");
    assert_eq!(b["To"], ALLOWED);
    let text = b["TextBody"].as_str().unwrap();
    assert!(text.starts_with("---------- Forwarded message ----------\nFrom: \"Night Fan\""));
    let hs = b["Headers"].to_string();
    assert!(
        hs.contains("X-Lilith-Forward") && !hs.contains("Reply-To"),
        "{hs}"
    );
}

#[test]
fn held_forward_never_reaches_egress() {
    let fx = fx();
    post(
        &fx,
        &to("first.json", "press@nocturne.example", "pm-f-3"),
        0,
    );
    let (_, t) = verify::add(&fx.ctx(), press(&fx), ALLOWED, NOW)
        .unwrap()
        .unwrap();
    verify::verify(&fx.ctx(), &t, NOW).unwrap().unwrap();
    // The owner narrows the allowlist after verification: the forward is held, not sent.
    testmode::set(&fx.ctx(), OWNER, Some(true), Some(&[]), NOW)
        .unwrap()
        .unwrap();
    assert_eq!(fwd(&fx).queued, 1);
    assert_eq!(run(&fx).held, 1);
    assert!(fx.egress.seen.lock().unwrap().is_empty());
}

#[test]
fn loop_guard_skips_our_own_forwards_and_our_domain() {
    let fx = fx();
    let (_, t) = verify::add(&fx.ctx(), press(&fx), ALLOWED, NOW)
        .unwrap()
        .unwrap();
    verify::verify(&fx.ctx(), &t, NOW).unwrap().unwrap();
    let mut marked = to("first.json", "press@nocturne.example", "pm-f-4");
    marked["Headers"] =
        serde_json::json!([{ "Name": "x-lilith-forward", "Value": "press@nocturne.example" }]);
    post(&fx, &marked, 0);
    let mut own = to("other_sender.json", "press@nocturne.example", "pm-f-5");
    own["FromFull"]["Email"] = "bookings@nocturne.example".into();
    post(&fx, &own, 0);
    let states: Vec<(String,)> = rows(&fx, "SELECT forward_state FROM mail_messages ORDER BY id");
    assert_eq!(states, vec![("none".into(),), ("pending".into(),)]);
    assert_eq!(
        fwd(&fx),
        forward::Forwarded {
            queued: 0,
            skipped: 1
        }
    );
    let why: Vec<(Option<String>,)> = rows(&fx, "SELECT skipped FROM mail_forward_log");
    assert_eq!(why[0].0.as_deref(), Some("loop: sender is on our domain"));
}
