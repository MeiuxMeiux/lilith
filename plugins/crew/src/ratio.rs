//! The ratio rule, pure: how many dependents a run's crew can supervise.
//! cap = min(seats - staff, adults x ratio + juniors x weight); fewer adults than the
//! minimum means 0 (no booking at all). Staff ride in the seats too.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rule {
    /// Dependents per adult.
    pub ratio: i64,
    /// Dependents each junior adds (0 = juniors only help).
    pub junior_weight: i64,
    /// Adults every run needs before it can take anyone.
    pub min_adults: i64,
}

/// The seats the crew allows. `seats` is the vehicle's seats (None = no seat limit here;
/// the runs plugin applies its own). Never negative.
pub fn cap(rule: Rule, adults: i64, juniors: i64, seats: Option<i64>) -> i64 {
    if adults < rule.min_adults.max(1) {
        return 0;
    }
    let by_ratio = adults
        .saturating_mul(rule.ratio)
        .saturating_add(juniors.saturating_mul(rule.junior_weight));
    let room = seats.map_or(i64::MAX, |s| s.saturating_sub(adults + juniors));
    by_ratio.min(room).max(0)
}

/// Booked seats over `cap` (flagged, never cancelled).
pub fn over(booked: i64, cap: i64) -> i64 {
    booked.saturating_sub(cap).max(0)
}
