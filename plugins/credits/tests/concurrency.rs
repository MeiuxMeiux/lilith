//! Two (or many) concurrent reserves on a temp-file store cannot both take the last
//! units, the holder's day cap or the global day cap.

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use common::{ada, quiet, rig, spend};
use lilith_plugin_credits::{Config, CreditError, Credits, Hold, Holder};

/// Run `n` threads that each reserve `units` for their holder at the same moment.
fn race(c: &Credits, holders: Vec<Holder>, units: u64) -> Vec<Result<Hold, CreditError>> {
    let gate = Arc::new(Barrier::new(holders.len()));
    let hs: Vec<_> = holders
        .into_iter()
        .map(|h| {
            let (c, gate) = (c.clone(), gate.clone());
            thread::spawn(move || {
                gate.wait();
                c.reserve(&spend(&h, units))
            })
        })
        .collect();
    hs.into_iter().map(|h| h.join().unwrap()).collect()
}

#[test]
fn last_units_go_to_exactly_one_reserve() {
    for _ in 0..5 {
        let r = rig(quiet());
        r.credits
            .purchase(&ada(), "nocturne-order-1", 3, None)
            .unwrap();
        let out = race(&r.credits, vec![ada(); 8], 2);
        let won = out.iter().filter(|o| o.is_ok()).count();
        assert_eq!(won, 1, "{out:?}");
        assert!(out
            .iter()
            .filter_map(|o| o.as_ref().err())
            .all(|e| matches!(e, CreditError::Insufficient { have: 1, asked: 2 })));
        assert_eq!(r.credits.balance(&ada()).unwrap(), 1);
    }
}

#[test]
fn the_global_day_cap_holds_under_contention() {
    let cfg = Config {
        global_day_cap: 5,
        ..quiet()
    };
    let r = rig(cfg);
    let holders: Vec<Holder> = (0..8)
        .map(|i| Holder::member(&format!("nocturne-m{i}")).unwrap())
        .collect();
    for (i, h) in holders.iter().enumerate() {
        r.credits
            .purchase(h, &format!("nocturne-order-{i}"), 10, None)
            .unwrap();
    }
    let out = race(&r.credits, holders, 2);
    assert_eq!(out.iter().filter(|o| o.is_ok()).count(), 2, "{out:?}");
    for e in out.iter().filter_map(|o| o.as_ref().err()) {
        assert!(
            matches!(
                e,
                CreditError::CapReached {
                    scope: "global",
                    cap: 5,
                    ..
                }
            ),
            "{e}"
        );
    }
}

#[test]
fn the_member_day_cap_holds_under_contention() {
    let r = rig(Config {
        member_day_cap: 4,
        ..quiet()
    });
    r.credits
        .purchase(&ada(), "nocturne-order-1", 50, None)
        .unwrap();
    let out = race(&r.credits, vec![ada(); 6], 3);
    assert_eq!(out.iter().filter(|o| o.is_ok()).count(), 1, "{out:?}");
    assert_eq!(r.credits.balance(&ada()).unwrap(), 47);
}
