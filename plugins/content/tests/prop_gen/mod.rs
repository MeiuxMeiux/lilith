//! Shared seeded generator for the `prop_*` suites (Q13-02a; copied for Q13-02b). No deps: xorshift64*.
//! `LILITH_PROP_SEED` (u64, default fixed) and `LILITH_PROP_N` (default 2000) steer every
//! suite. Iteration `i` reseeds from (seed, i), so a failure replays from the two numbers
//! printed with it.
#![allow(dead_code)]

pub mod folder;
pub mod html;
pub mod json;
pub mod junk;
pub mod strs;
pub mod urls;

use std::panic::{catch_unwind, AssertUnwindSafe};

pub const DEFAULT_SEED: u64 = 0x5eed_1302_0a00_0001;
pub const DEFAULT_N: u64 = 2000;

fn env_u64(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(d)
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64, iter: u64) -> Self {
        let mut r = Rng((seed ^ iter.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1);
        (0..4).for_each(|_| {
            r.next();
        });
        r
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// True with probability 1/n.
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// Run `f` for every iteration; any `Err` or panic fails with seed + iteration.
pub fn run(name: &str, f: impl Fn(&mut Rng) -> Result<(), String>) {
    run_div(name, 1, f)
}

/// [`run`] over `N / div` iterations (at least 1), for cases that touch a store or disk.
pub fn run_div(name: &str, div: u64, f: impl Fn(&mut Rng) -> Result<(), String>) {
    let seed = env_u64("LILITH_PROP_SEED", DEFAULT_SEED);
    let n = (env_u64("LILITH_PROP_N", DEFAULT_N) / div.max(1)).max(1);
    for i in 0..n {
        let mut r = Rng::new(seed, i);
        let out = catch_unwind(AssertUnwindSafe(|| f(&mut r)));
        let msg = match out {
            Ok(Ok(())) => continue,
            Ok(Err(e)) => e,
            Err(p) => format!(
                "panic: {}",
                p.downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default()
            ),
        };
        panic!("{name}: LILITH_PROP_SEED={seed} iteration {i} (of {n}): {msg}");
    }
}
