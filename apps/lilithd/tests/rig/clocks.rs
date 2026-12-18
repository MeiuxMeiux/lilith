//! One `ManualClock` per process-wide clock seam. Every test lives in one binary
//! (tests/it.rs), and a kit is compiled once per test module that includes it, so each
//! kit copy must hand over this one clock instead of installing its own.

use std::sync::{Arc, OnceLock};

use lilith_kernel::limits::{Clock, ManualClock};
use lilithd::wire::now_ms;

fn once(
    c: &'static OnceLock<ManualClock>,
    install: fn(Arc<dyn Clock>) -> bool,
) -> &'static ManualClock {
    c.get_or_init(|| {
        let m = ManualClock::at(u64::try_from(now_ms()).unwrap());
        assert!(install(Arc::new(m.clone())), "clock set once");
        m
    })
}

/// The anansi guard's clock (anansi_kit, members_kit).
pub fn anansi() -> &'static ManualClock {
    static C: OnceLock<ManualClock> = OnceLock::new();
    once(&C, lilithd::wire::anansi::use_clock)
}

/// The intake bot check's clock (intake_kit).
#[cfg(feature = "intake")]
pub fn intake() -> &'static ManualClock {
    static C: OnceLock<ManualClock> = OnceLock::new();
    once(&C, lilithd::wire::intake::bot::use_clock)
}

/// The commerce bot check's clock (commerce_kit).
#[cfg(feature = "commerce")]
pub fn commerce() -> &'static ManualClock {
    static C: OnceLock<ManualClock> = OnceLock::new();
    once(&C, lilithd::wire::commerce::bot::use_clock)
}

/// The tickets bot check's clock (tickets_kit).
#[cfg(feature = "tickets")]
pub fn tickets() -> &'static ManualClock {
    static C: OnceLock<ManualClock> = OnceLock::new();
    once(&C, lilithd::wire::tickets_gate::tickets::bot::use_clock)
}

/// The funnels capture guard's clock (funnels_kit).
#[cfg(feature = "funnels")]
pub fn funnels() -> &'static ManualClock {
    static C: OnceLock<ManualClock> = OnceLock::new();
    once(&C, lilithd::wire::funnels_bot::use_clock)
}
