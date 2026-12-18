//! BK-10 part 2: scenarios S3-S7 and S9 through lilithd. Each one switches the live
//! booking setup (POST /p/intake/admin/booking/setup) along the presets' one-tap
//! alternatives, then runs the engine on the rules lilithd hands back, so the matrix
//! proves the rules an owner picks are the rules the math uses. Plugin tests hold the
//! edge cases; this file holds one row per scenario. S5 and S9: booking_matrix_stay.rs.
#![cfg(feature = "intake")]

mod booking_matrix_kit;
mod intake_kit;
use crate::rig;

use booking_matrix_kit::setup;

use lilith_plugin_intake::engine::group::{place, shrink, Placed};
use lilith_plugin_intake::engine::quote::charter;
use lilith_plugin_intake::engine::recur::{expand, Freq, Series};
use lilith_plugin_intake::engine::slots::{day_slots, overlaps, Hours};
use lilith_plugin_intake::engine::zone::{local, zone};

const H: i64 = 3_600_000;

#[tokio::test]
async fn s3_charter_bills_the_four_hour_minimum_and_caps_the_party() {
    let r = setup(&["charter-hourly"]).await;
    let q = charter(&r, 0, 3 * H, 12).unwrap();
    assert_eq!(
        (q.units, q.subtotal_cents, q.gratuity_cents),
        (4, 60_000, 12_000)
    );
    assert_eq!(q.total_cents, 72_000, "600 + 120 = 720");
    assert!(charter(&r, 0, 4 * H, 19).is_err(), "over the 18 cap");
    assert!(
        overlaps((0, 4 * H), (3 * H, 7 * H)),
        "same vehicle, same hours"
    );
}

#[tokio::test]
async fn s4_appointments_skip_spring_forward_and_never_double_fall_back() {
    let r = setup(&["appointment-slots"]).await;
    let (slot, buf) = (r.slot_minutes.unwrap(), r.buffer_minutes.unwrap());
    assert_eq!((slot, buf), (30, 10));
    let tz = zone("America/New_York").unwrap();
    let h = Hours {
        open: "01:00".parse().unwrap(),
        close: "05:00".parse().unwrap(),
    };
    let spring = day_slots("2027-03-14".parse().unwrap(), &tz, h, slot, buf, &[]).unwrap();
    assert!(!spring.is_empty());
    for s in &spring {
        assert_ne!(
            local(s.0, &tz).unwrap().time().hour(),
            2,
            "02:xx does not exist"
        );
    }
    let h = Hours {
        open: "01:00".parse().unwrap(),
        close: "05:00".parse().unwrap(),
    };
    let fall = day_slots("2027-11-07".parse().unwrap(), &tz, h, slot, buf, &[]).unwrap();
    assert!(fall
        .windows(2)
        .all(|w| w[0].1 + i64::from(buf) * 60_000 <= w[1].0));
}

#[tokio::test]
async fn s6_eight_weekly_classes_with_one_blackout_keep_seven() {
    let r = setup(&["appointment-slots", "recurring-class"]).await;
    let tz = zone("America/Denver").unwrap();
    let s = Series {
        first: "2027-02-01T18:00".parse().unwrap(),
        freq: Freq::Weekly,
        count: Some(8),
        until: None,
    };
    let (slot, max) = (r.slot_minutes.unwrap(), r.max_occurrences.unwrap());
    let e = expand(&s, &tz, slot, max, &|d| d.to_string() == "2027-02-15", &[]).unwrap();
    assert_eq!(e.kept.len(), 7);
    assert_eq!(e.skipped, vec![("2027-02-15".to_string(), "blocked")]);
    let ns: Vec<u32> = e.kept.iter().map(|o| o.n).collect();
    assert!(
        !ns.contains(&3) && ns.contains(&8),
        "each occurrence keeps its number"
    );
}

#[tokio::test]
async fn s7_a_party_of_six_is_one_booking_and_drops_to_four() {
    let r = setup(&["group-party"]).await;
    assert_eq!(place(&r, 0, 6).unwrap(), Placed::Confirmed);
    assert_eq!(shrink(&r, 6, 2).unwrap(), 4);
    assert!(
        shrink(&r, 6, 5).is_err(),
        "under the minimum of 2: cancel instead"
    );
    assert!(place(&r, 0, 21).is_err(), "over the maximum of 20");
}
