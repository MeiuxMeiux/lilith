//! Staff roles for runs (DD-16) as data: the host seeds them as custom roles through
//! `lilith_auth::magic::run_roles::seed_roles`, which skips a permission until its
//! plugin registers it (so a later split such as `runs.dispatch` lands on the next seed).
//!
//! - dispatcher: global; runs, stops, crew assignment, bookings, messages. Never
//!   `runs.manage` (refunds live there) and never medical detail.
//! - supervisor: scoped to the runs they are assigned; manifest, allergy flags,
//!   check-in/out, incidents; medical detail only through the reason path.
//! - helper: scoped to the runs they are assigned; headcount per leg only.
//!
//! Supervisor and helper grants expire at [`grant_until`]: the end of the run day in
//! the run's own zone.

use jiff::civil::Date;
use jiff::tz::TimeZone;

/// `(role, permissions)` seeded as custom roles.
pub const ROLES: &[(&str, &[&str])] = &[
    (
        "dispatcher",
        &[
            "runs.dispatch",
            "runs.day.view",
            "crew.view",
            "crew.manage",
            "household.view",
        ],
    ),
    (
        "supervisor",
        &[
            "runs.dayof",
            "runs.day.view",
            "crew.view",
            "household.view",
            "household.medical.view",
        ],
    ),
    ("helper", &["runs.headcount", "runs.day.view"]),
];

/// Roles whose grants are scoped to one run and expire with its day.
pub const RUN_SCOPED: &[&str] = &["supervisor", "helper"];

/// Unix ms when the run day `day` (YYYY-MM-DD) ends in zone `tz`: the start of the next
/// day there. `None` for a bad date or an unknown zone (refuse the grant).
pub fn grant_until(day: &str, tz: &str) -> Option<i64> {
    let next = day.parse::<Date>().ok()?.tomorrow().ok()?;
    let zone = TimeZone::get(tz).ok()?;
    Some(next.to_zoned(zone).ok()?.timestamp().as_millisecond())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_day_ends_at_local_midnight() {
        // 2026-07-04 ends at 2026-07-05 00:00 in New York (UTC-4) = 04:00 UTC.
        let end = grant_until("2026-07-04", "America/New_York").unwrap();
        let utc = grant_until("2026-07-04", "UTC").unwrap();
        assert_eq!(end - utc, 4 * 60 * 60 * 1000);
        assert_eq!(utc % (24 * 60 * 60 * 1000), 0);
        assert_eq!(grant_until("2026-02-30", "UTC"), None);
        assert_eq!(grant_until("2026-07-04", "Mars/Olympus"), None);
    }

    #[test]
    fn no_refunds_or_medical_for_dispatch_and_helpers_count_only() {
        let perms = |r: &str| ROLES.iter().find(|x| x.0 == r).unwrap().1;
        assert!(!perms("dispatcher").contains(&"runs.manage"));
        assert!(!perms("dispatcher").iter().any(|p| p.contains("medical")));
        assert_eq!(perms("helper"), &["runs.headcount", "runs.day.view"]);
        assert!(RUN_SCOPED.iter().all(|r| ROLES.iter().any(|x| x.0 == *r)));
    }
}
