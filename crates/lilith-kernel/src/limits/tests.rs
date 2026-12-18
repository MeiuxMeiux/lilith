//! Unit tests: buckets, hashing, form guard, PoW. Injectable clock, no sleeps.

use super::*;
use std::{net::IpAddr, sync::Arc};

fn salt() -> Salt {
    Salt::generate()
}

#[test]
fn bucket_allows_burst_then_waits_then_refills() {
    let mut b = Buckets::new(
        Limit {
            burst: 3,
            per_sec: 1.0,
        },
        10,
    );
    let k = salt().hash_account("a");
    for _ in 0..3 {
        assert!(b.take(k, 0).is_ok());
    }
    assert_eq!(b.take(k, 0), Err(1000));
    assert!(matches!(b.take(k, 400), Err(600..=601)));
    assert!(b.take(k, 1000).is_ok());
}

#[test]
fn bucket_key_count_is_bounded() {
    let s = salt();
    let mut b = Buckets::new(
        Limit {
            burst: 1,
            per_sec: 1.0,
        },
        8,
    );
    for i in 0..1000u64 {
        let _ = b.take(s.hash_account(&i.to_string()), i);
        assert!(b.len() <= 8);
    }
}

#[test]
fn ips_are_salted_hashes_and_ipv6_groups_by_64() {
    let (a, b) = (salt(), salt());
    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    assert_eq!(a.hash_ip(ip), a.hash_ip(ip));
    assert_ne!(a.hash_ip(ip), b.hash_ip(ip), "salt must change the key");
    let mapped: IpAddr = "::ffff:203.0.113.7".parse().unwrap();
    assert_eq!(a.hash_ip(ip), a.hash_ip(mapped));
    let v6a: IpAddr = "2001:db8:1:2::1".parse().unwrap();
    let v6b: IpAddr = "2001:db8:1:2:ffff::9".parse().unwrap();
    let v6c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
    assert_eq!(a.hash_ip(v6a), a.hash_ip(v6b));
    assert_ne!(a.hash_ip(v6a), a.hash_ip(v6c));
    let shown = format!("{:?} {:?}", a.hash_ip(ip), a);
    assert!(
        !shown.contains("203.0.113.7") && shown.len() < 40,
        "{shown}"
    );
}

fn guard(clock: &ManualClock) -> FormGuard {
    FormGuard::new(salt(), Arc::new(clock.clone()), 2_000, 3_600_000)
}

#[test]
fn form_guard_traps_honeypot_fast_stale_and_forged() {
    let clock = ManualClock::at(1_000_000);
    let g = guard(&clock);
    let tok = g.issue();
    clock.advance(500);
    assert_eq!(g.check(&tok, ""), Err(FormReject::TooFast));
    clock.advance(2_000);
    assert_eq!(g.check(&tok, "http://spam"), Err(FormReject::Honeypot));
    assert_eq!(g.check(&tok, ""), Ok(()));
    let forged = format!("1000000.{}", "0".repeat(32));
    assert_eq!(g.check(&forged, ""), Err(FormReject::Invalid));
    assert_eq!(g.check("junk", ""), Err(FormReject::Invalid));
    assert_eq!(
        guard(&clock).check(&tok, ""),
        Err(FormReject::Invalid),
        "other salt"
    );
    clock.advance(3_600_000);
    assert_eq!(g.check(&tok, ""), Err(FormReject::Stale));
}

fn pow(clock: &ManualClock, max_seen: usize) -> Pow {
    Pow::new(salt(), Arc::new(clock.clone()), 8, 60_000, max_seen)
}

#[test]
fn pow_accepts_once_and_rejects_wrong_replayed_stale() {
    let clock = ManualClock::at(5_000);
    let p = pow(&clock, 16);
    let ch = p.issue();
    let sol = solve(&ch).unwrap();
    let wrong = (0u64..)
        .map(|n| n.to_string())
        .find(|s| super::pow::leading_zeros(&ch, s) < 8)
        .unwrap();
    assert_eq!(p.verify(&ch, &wrong), Err(PowReject::Wrong));
    assert_eq!(p.verify(&ch, "-1"), Err(PowReject::Wrong));
    assert_eq!(p.verify(&ch, &sol), Ok(()));
    assert_eq!(p.verify(&ch, &sol), Err(PowReject::Replayed));
    let old = p.issue();
    let old_sol = solve(&old).unwrap();
    clock.advance(60_001);
    assert_eq!(p.verify(&old, &old_sol), Err(PowReject::Stale));
    let easier = ch.replacen(".8.", ".0.", 1);
    assert_eq!(p.verify(&easier, "0"), Err(PowReject::Invalid));
    assert_eq!(
        pow(&clock, 16).verify(&ch, &sol),
        Err(PowReject::Invalid),
        "other salt"
    );
}

#[test]
fn pow_replay_set_is_bounded() {
    let clock = ManualClock::at(0);
    let p = pow(&clock, 4);
    for _ in 0..4 {
        let ch = p.issue();
        assert_eq!(p.verify(&ch, &solve(&ch).unwrap()), Ok(()));
    }
    let ch = p.issue();
    let sol = solve(&ch).unwrap();
    assert_eq!(
        p.verify(&ch, &sol),
        Err(PowReject::Busy),
        "full of live nonces"
    );
    assert_eq!(p.seen_len(), 4);
    clock.advance(60_001);
    let fresh = p.issue();
    assert_eq!(p.verify(&fresh, &solve(&fresh).unwrap()), Ok(()));
    assert_eq!(p.seen_len(), 1, "expired nonces pruned");
}
