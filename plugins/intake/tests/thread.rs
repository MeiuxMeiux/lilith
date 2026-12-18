//! MSG-03 reply threads: a carrier number finds the live request whose typed phone
//! matches (any punctuation, newest wins), the text joins its thread, a stranger or a
//! declined request keeps nothing, long texts are cut, and the thread is append-only.

mod request_rig;

use lilith_anansi::Verdict;
use lilith_plugin_intake::request::{phone_key, NewRequest, ReqAction as A, MAX_THREAD_BODY};
use request_rig::{act, details, local, on, Rig};
use serde_json::json;

fn ask_phone(r: &Rig, email: &str, phone: &str, day: i8) -> String {
    let mut d = details();
    d.insert("phone".into(), json!(phone));
    let n = NewRequest {
        email,
        name: "Ada Nocturne",
        start_ms: local(2026, 12, day, 20, 0),
        end_ms: local(2026, 12, day, 23, 0),
        details: d,
        source: "site:book",
    };
    r.intake
        .submit_request(&n, Verdict::Ham)
        .unwrap()
        .to_string()
}

#[test]
fn phone_key_reads_typed_numbers_as_e164_digits() {
    assert_eq!(
        phone_key("+1 (555) 010-2000").as_deref(),
        Some("15550102000")
    );
    assert_eq!(phone_key("(555) 010-2000").as_deref(), Some("15550102000"));
    assert_eq!(phone_key("+15550102000").as_deref(), Some("15550102000"));
    assert_eq!(
        phone_key("+44 20 7946 0000").as_deref(),
        Some("442079460000")
    );
    assert_eq!(phone_key("555-0100"), None, "too short to match anyone");
    assert_eq!(phone_key(""), None);
}

#[test]
fn a_reply_joins_the_newest_live_request_with_that_phone() {
    let r = on();
    let old = ask_phone(&r, "a@nocturne.example", "(555) 010-2000", 4);
    let new = ask_phone(&r, "b@nocturne.example", "555.010.2000", 5);
    let other = ask_phone(&r, "c@nocturne.example", "+1 555 010 3000", 6);
    let got = r
        .intake
        .thread_inbound("+15550102000", "Can we start at 9?")
        .unwrap();
    assert_eq!(got.as_deref(), Some(new.as_str()), "newest wins");
    let t = r.intake.thread(&new).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].dir.as_str(), t[0].channel.as_str()), ("in", "sms"));
    assert_eq!(t[0].body, "Can we start at 9?");
    assert!(r.intake.thread(&old).unwrap().is_empty());
    assert!(r.intake.thread(&other).unwrap().is_empty());
    act(&r, &new, A::Decline, false).unwrap();
    let got = r
        .intake
        .thread_inbound("+15550102000", "still on?")
        .unwrap();
    assert_eq!(got.as_deref(), Some(old.as_str()), "declined is not live");
}

#[test]
fn a_stranger_keeps_nothing_and_long_texts_are_cut() {
    let r = on();
    let id = ask_phone(&r, "a@nocturne.example", "+1 555 010 2000", 4);
    assert_eq!(r.intake.thread_inbound("+15550109999", "hi").unwrap(), None);
    assert_eq!(r.intake.thread_inbound("not a number", "hi").unwrap(), None);
    let long = "x".repeat(MAX_THREAD_BODY + 50);
    r.intake.thread_inbound("+15550102000", &long).unwrap();
    let t = r.intake.thread(&id).unwrap();
    assert_eq!(t[0].body.chars().count(), MAX_THREAD_BODY);
}

#[test]
fn the_thread_is_append_only() {
    let r = on();
    let id = ask_phone(&r, "a@nocturne.example", "+15550102000", 4);
    r.intake.thread_inbound("+15550102000", "hello").unwrap();
    let upd = r
        .store
        .write(|t| t.execute("UPDATE intake_thread SET body = 'x'", ()));
    assert!(upd.is_err());
    let q = "DELETE FROM intake_thread WHERE request_id = ?1";
    let del = r.store.write(|t| t.execute(q, [&id]));
    assert!(del.is_err());
    assert_eq!(r.intake.thread(&id).unwrap().len(), 1);
}
