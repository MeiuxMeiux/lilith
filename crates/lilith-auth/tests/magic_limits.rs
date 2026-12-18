//! DD-16 magic links: per-address and per-IP limits; unknown and staff addresses get the
//! same answer and the same work (enumeration-safe, timing included).

mod magic_kit;

use std::time::Instant;

use lilith_auth::magic::{Error, Policy, NEUTRAL};
use magic_kit::{rig, rows, MIN};

#[test]
fn unknown_and_staff_addresses_look_the_same() {
    let r = rig(Policy::default());
    assert!(!NEUTRAL.is_empty());
    for addr in ["nobody@nocturne.test", "admin@nocturne.test"] {
        let before = rows(&r);
        assert!(r.mg.request(&r.store, addr, "b").unwrap().link.is_none());
        assert_eq!(rows(&r), before + 1, "same write for {addr}");
    }
    assert!(matches!(
        r.mg.request(&r.store, "no-at-sign", "b"),
        Err(Error::BadAddress)
    ));
}

#[test]
fn enumeration_safe_timing() {
    let lots = Policy {
        per_address: 1000,
        per_ip: 1000,
        ..Policy::default()
    };
    let r = rig(lots);
    let time = |addr: &str| {
        let mut v: Vec<u128> = (0..25)
            .map(|_| {
                let t = Instant::now();
                r.mg.request(&r.store, addr, "c").unwrap();
                t.elapsed().as_micros()
            })
            .collect();
        v.sort_unstable();
        v[12].max(1)
    };
    let (known, unknown) = (time("guardian@nocturne.test"), time("ghost@nocturne.test"));
    let ratio = known.max(unknown) as f64 / known.min(unknown) as f64;
    assert!(ratio < 3.0, "median known {known}us vs unknown {unknown}us");
}

#[test]
fn limits_count_per_address_and_per_ip_known_or_not() {
    let r = rig(Policy::default());
    for _ in 0..3 {
        r.mg.request(&r.store, "ghost@nocturne.test", "d").unwrap();
    }
    let e =
        r.mg.request(&r.store, "GHOST@nocturne.test", "e")
            .unwrap_err();
    assert!(matches!(e, Error::Limited), "per address, any IP");
    for i in 0..7 {
        r.mg.request(&r.store, &format!("p{i}@nocturne.test"), "d")
            .unwrap();
    }
    let e =
        r.mg.request(&r.store, "guardian@nocturne.test", "d")
            .unwrap_err();
    assert!(matches!(e, Error::Limited), "per IP");
    let before = rows(&r);
    r.clock.advance(15 * MIN + 1);
    r.mg.request(&r.store, "guardian@nocturne.test", "d")
        .unwrap();
    assert_eq!(
        rows(&r),
        before + 1,
        "window slides; limited tries wrote nothing"
    );
}
