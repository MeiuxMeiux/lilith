//! Every refusal: replay, wrong verifier, late, unapproved, removed, too many.

use super::tests_rig::{rig, VERIFIER};
use super::*;

fn why(e: Event) -> &'static str {
    match e {
        Event::Refused { why, .. } => why,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[test]
fn a_code_works_once() {
    let r = rig();
    let code = r.code();
    r.redeem(&code, VERIFIER).unwrap();
    assert!(matches!(r.redeem(&code, VERIFIER), Err(Error::Invalid)));
    assert_eq!(r.sessions_count(), 1);
}

#[test]
fn a_wrong_verifier_gets_nothing_and_burns_the_code() {
    let r = rig();
    let code = r.code();
    let other = VERIFIER.replace("nocturne", "attacker");
    assert!(matches!(r.redeem(&code, &other), Err(Error::Invalid)));
    assert_eq!(why(r.last()), "wrong verifier");
    assert!(matches!(r.redeem(&code, VERIFIER), Err(Error::Invalid)));
    assert_eq!(r.sessions_count(), 0);
}

#[test]
fn a_code_dies_after_60_seconds() {
    let r = rig();
    let code = r.code();
    r.clock.advance(60_000);
    assert!(matches!(r.redeem(&code, VERIFIER), Err(Error::Invalid)));
    assert_eq!(why(r.last()), "expired");
    assert_eq!(r.sessions_count(), 0);
}

#[test]
fn a_request_is_approved_once_and_within_10_minutes() {
    let r = rig();
    let approve = |req: &str| r.app.approve(&r.store, &r.rec, req, r.who);
    let req = r.start();
    approve(&req).unwrap();
    assert!(matches!(approve(&req), Err(Error::Invalid)), "twice");
    let late = r.start();
    r.clock.advance(Policy::default().request_ttl_ms);
    assert!(matches!(approve(&late), Err(Error::Invalid)), "late");
    for junk in ["", "ab", &"AB".repeat(32), &"0".repeat(64)] {
        assert!(matches!(approve(junk), Err(Error::Invalid)), "{junk}");
    }
}

#[test]
fn the_request_token_is_not_a_code() {
    let r = rig();
    let req = r.start();
    assert!(matches!(r.redeem(&req, VERIFIER), Err(Error::Invalid)));
    r.app.approve(&r.store, &r.rec, &req, r.who).unwrap();
    assert!(matches!(r.redeem(&req, VERIFIER), Err(Error::Invalid)));
    assert_eq!(r.sessions_count(), 0);
}

#[test]
fn a_passkey_removed_before_the_redeem_signs_nobody_in() {
    let r = rig();
    let code = r.code();
    let q = "UPDATE passkeys SET revoked_at = '2026-12-22T00:00:00.000Z' WHERE id = ?1";
    r.store.write(|c| c.execute(q, [r.who.passkey])).unwrap();
    assert!(matches!(r.redeem(&code, VERIFIER), Err(Error::Invalid)));
    assert_eq!(why(r.last()), "passkey removed");
    assert_eq!(r.sessions_count(), 0);
}

#[test]
fn a_challenge_must_be_s256_shaped() {
    let r = rig();
    let padded = format!("{}=", s256(VERIFIER));
    for bad in ["", "plain", VERIFIER, &padded, &"!".repeat(43)] {
        let e = r.app.start(&r.store, bad, "ip:x");
        assert!(matches!(e, Err(Error::BadChallenge)), "{bad}");
    }
}

#[test]
fn starts_are_limited_per_ip_and_the_window_slides() {
    let r = rig();
    let start = |ip| r.app.start(&r.store, &s256(VERIFIER), ip);
    for _ in 0..Policy::default().per_ip {
        start("ip:192.0.2.1").unwrap();
    }
    assert!(matches!(start("ip:192.0.2.1"), Err(Error::Limited)));
    start("ip:192.0.2.2").unwrap();
    r.clock.advance(Policy::default().window_ms);
    start("ip:192.0.2.1").unwrap();
}
