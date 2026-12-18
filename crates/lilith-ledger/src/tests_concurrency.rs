//! Property: however threads interleave reserve/commit/release, held + committed spend
//! never passes the cap, and the ledger agrees with what the threads were granted.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

use crate::tests::{charge, fixture, NOV_END};
use crate::{BudgetError, ManualClock, Period};

const SCOPE: &str = "nocturne.art";

/// splitmix64: a tiny seeded PRNG, so failures replay by seed.
fn next(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn run_case(seed: u64) {
    let clock = ManualClock::at(NOV_END - 60_000);
    let (_d, l) = fixture(&clock);
    let mut s = seed;
    let cap = 500 + next(&mut s) % 4_000;
    l.set_cap_unchecked(SCOPE, Period::Month, cap, "owner")
        .unwrap();
    let granted = Arc::new(AtomicU64::new(0)); // held + committed, per the threads
    let handles: Vec<_> = (0..8u64)
        .map(|t| {
            let (l, granted) = (l.clone(), granted.clone());
            let mut s = seed ^ (t + 1).wrapping_mul(0xA24B_AED4_963E_E407);
            thread::spawn(move || {
                for _ in 0..16 {
                    let ask = 1 + next(&mut s) % 400;
                    match l.reserve(&charge(SCOPE, ask)) {
                        Ok(h) => match next(&mut s) % 3 {
                            0 => l.release(h.id).unwrap(),
                            1 => {
                                let actual = next(&mut s) % (ask + 1);
                                l.commit(h.id, actual).unwrap();
                                granted.fetch_add(actual, Ordering::SeqCst);
                            }
                            _ => {
                                granted.fetch_add(ask, Ordering::SeqCst);
                            }
                        },
                        Err(BudgetError::CapReached { .. }) => {}
                        Err(e) => panic!("seed {seed}: {e}"),
                    }
                    let spent = l.spent(SCOPE, Period::Month).unwrap();
                    assert!(spent <= cap, "seed {seed}: spent {spent} > cap {cap}");
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let spent = l.spent(SCOPE, Period::Month).unwrap();
    assert!(spent <= cap, "seed {seed}: spent {spent} > cap {cap}");
    assert_eq!(spent, granted.load(Ordering::SeqCst), "seed {seed}");
}

#[test]
fn concurrent_reserves_never_exceed_the_cap() {
    for seed in 0..12 {
        run_case(seed);
    }
}
