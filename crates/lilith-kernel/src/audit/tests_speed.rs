//! Audit log speed: a debug smoke and the release 10k bench.

use std::time::Instant;

use super::tests::{add, ev, fresh};
use super::{verify, Verdict};

fn timed_appends(n: usize) -> std::time::Duration {
    let (_d, _p, s) = fresh();
    let start = Instant::now();
    for i in 0..n {
        add(&s, &ev(i));
    }
    let took = start.elapsed();
    assert!(matches!(verify(&s).unwrap(), Verdict::Intact { rows, .. } if rows == n as i64));
    took
}

#[test]
fn smoke_many_appends_debug() {
    timed_appends(3000); // crosses a verify page boundary
}

/// `cargo test -p lilith-kernel --release -- --ignored audit`
#[test]
#[ignore]
fn bench_10k_appends_under_a_second() {
    let took = timed_appends(10_000);
    eprintln!("10k audit appends: {took:?}");
    assert!(took.as_secs_f64() < 1.0, "took {took:?}");
}
