//! BK-03: charter quote math (S3) and deposit off / optional / required (S9).

use lilith_plugin_intake::engine::mode::Deposit;
use lilith_plugin_intake::engine::preset::resolve;
use lilith_plugin_intake::engine::quote::{charter, share};
use lilith_plugin_intake::engine::rules::Rules;

const H: i64 = 3_600_000;

fn rules(extra: &str) -> Rules {
    resolve(&format!("preset = \"charter-hourly\"\n[rules]\n{extra}"))
        .unwrap()
        .rules
}

#[test]
fn four_hours_is_600_plus_120_gratuity_is_720() {
    let q = charter(&rules(""), 0, 4 * H, 12).unwrap();
    assert_eq!(
        (q.units, q.subtotal_cents, q.gratuity_cents, q.total_cents),
        (4, 60_000, 12_000, 72_000)
    );
    assert_eq!(
        (q.deposit, q.deposit_cents, q.balance_cents),
        (Deposit::Off, 0, 72_000)
    );
}

#[test]
fn three_hours_asked_bills_the_four_hour_minimum() {
    assert_eq!(
        charter(&rules(""), 0, 3 * H, 1).unwrap().total_cents,
        72_000
    );
}

#[test]
fn a_part_hour_rounds_up_to_the_next_hour() {
    let q = charter(&rules(""), 0, 5 * H + 60_000, 1).unwrap();
    assert_eq!(q.units, 6);
    assert_eq!(q.total_cents, 6 * 15_000 * 12 / 10);
}

#[test]
fn party_over_capacity_or_empty_is_refused() {
    assert!(charter(&rules(""), 0, 4 * H, 19).is_err());
    assert!(charter(&rules(""), 0, 4 * H, 0).is_err());
    assert!(charter(&rules(""), 4 * H, 4 * H, 1).is_err());
}

#[test]
fn deposit_optional_and_required_split_the_total() {
    for d in ["optional", "required"] {
        let q = charter(
            &rules(&format!("deposit = \"{d}\"\ndeposit_bp = 2500")),
            0,
            4 * H,
            5,
        )
        .unwrap();
        assert_eq!((q.deposit_cents, q.balance_cents), (18_000, 54_000), "{d}");
    }
}

#[test]
fn no_gratuity_and_odd_cents_round_half_up() {
    let q = charter(
        &rules("gratuity_bp = 0\nrate_cents_per_hour = 9999"),
        0,
        4 * H,
        1,
    )
    .unwrap();
    assert_eq!((q.gratuity_cents, q.total_cents), (0, 39_996));
    assert_eq!(share(1, 5_000), 1);
    assert_eq!(share(3, 1_500), 0);
}
