//! Capacity math: adults x ratio + juniors x weight, minimum adults, seats cap.

use lilith_plugin_crew::ratio::{cap, over};
use lilith_plugin_crew::Rule;

const R: Rule = Rule {
    ratio: 8,
    junior_weight: 2,
    min_adults: 2,
};

#[test]
fn adults_times_ratio_plus_junior_weight() {
    assert_eq!(cap(R, 2, 0, None), 16);
    assert_eq!(cap(R, 3, 2, None), 28);
}

#[test]
fn under_the_minimum_adults_takes_nobody() {
    assert_eq!(cap(R, 1, 5, None), 0);
    assert_eq!(
        cap(Rule { min_adults: 0, ..R }, 0, 4, None),
        0,
        "juniors alone never supervise"
    );
}

#[test]
fn seats_minus_staff_caps_it() {
    // 24 seats, 3 staff ride: 21 left, below the ratio's 24.
    assert_eq!(
        cap(
            Rule {
                junior_weight: 0,
                ..R
            },
            3,
            0,
            Some(24)
        ),
        21
    );
    assert_eq!(cap(R, 2, 0, Some(1)), 0, "never negative");
}

#[test]
fn overbooked_counts_seats_over_the_cap() {
    assert_eq!(over(20, 16), 4);
    assert_eq!(over(10, 16), 0);
}
