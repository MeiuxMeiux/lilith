//! The daily free grant: once per holder per UTC day, lazily, idempotent under
//! concurrency, expiring at the next UTC midnight. Guests have their own grant and cap.

mod common;

use std::thread;

use common::{ada, quiet, rig, spend, to_midnight, NOW};
use lilith_plugin_credits::{Config, CreditError, Holder};

fn daily() -> Config {
    Config {
        daily_member: 10,
        daily_guest: 3,
        guest_day_cap: 2,
        ..quiet()
    }
}

#[test]
fn granted_once_per_day_on_first_read() {
    let r = rig(daily());
    let c = &r.credits;
    assert!(
        c.export(&ada()).unwrap().grants.is_empty(),
        "nothing before the first read"
    );
    assert_eq!(c.balance(&ada()).unwrap(), 10);
    assert_eq!(c.balance(&ada()).unwrap(), 10);
    let h = c.reserve(&spend(&ada(), 4)).unwrap();
    c.settle(h.id).unwrap();
    assert_eq!(c.balance(&ada()).unwrap(), 6);
    assert_eq!(c.export(&ada()).unwrap().grants.len(), 1);
    // Next UTC day: yesterday's leftover lapses, a fresh 10 arrives.
    r.clock.advance(to_midnight(NOW));
    assert_eq!(c.balance(&ada()).unwrap(), 10);
    assert_eq!(c.export(&ada()).unwrap().grants.len(), 2);
}

#[test]
fn concurrent_first_reads_grant_once() {
    let r = rig(daily());
    let hs: Vec<_> = (0..8)
        .map(|_| {
            let c = r.credits.clone();
            thread::spawn(move || c.balance(&ada()).unwrap())
        })
        .collect();
    for h in hs {
        assert_eq!(h.join().unwrap(), 10);
    }
    assert_eq!(r.credits.export(&ada()).unwrap().grants.len(), 1);
}

#[test]
fn guests_get_their_own_grant_and_lower_cap() {
    let r = rig(daily());
    let g = Holder::guest("nocturne-visitor").unwrap();
    assert_eq!(g.key(), "guest:nocturne-visitor");
    assert!(Holder::member("guest:sneaky").is_err());
    assert_eq!(r.credits.balance(&g).unwrap(), 3);
    let _h = r.credits.reserve(&spend(&g, 2)).unwrap();
    let e = r.credits.reserve(&spend(&g, 1)).unwrap_err();
    assert!(matches!(
        e,
        CreditError::CapReached {
            scope: "guest",
            cap: 2,
            used: 2,
            asked: 1
        }
    ));
    // A guest cap above the member cap is clamped down.
    let cfg = Config {
        guest_day_cap: 5_000,
        ..quiet()
    }
    .normalized();
    assert_eq!(cfg.guest_day_cap, cfg.member_day_cap);
}
