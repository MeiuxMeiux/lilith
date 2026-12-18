//! `valid_for`: expiry by days and by season end; a new version invalidates nothing
//! already signed, and the document setting decides latest-only or any unexpired.

use crate::common;

use common::{DAY, NOW};
use lilith_plugin_waivers::Expiry;

#[test]
fn expires_after_its_days() {
    let r = common::rig();
    r.doc(true, 30);
    let s = r.sign(1, "dep-a");
    assert_eq!(s.expires_ms, NOW + 30 * DAY);
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW + DAY)
        .unwrap()
        .is_some());
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW + 30 * DAY)
        .unwrap()
        .is_none());
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW - 1)
        .unwrap()
        .is_none());
    assert!(r
        .w
        .valid_for("dep-b", "night-run", NOW + DAY)
        .unwrap()
        .is_none());
}

#[test]
fn expires_at_season_end_and_refuses_after_it() {
    let r = common::rig();
    let end = NOW + 90 * DAY;
    r.w.create_doc("admin-1", "night-run", "Nocturne night run", true)
        .unwrap();
    r.w.publish("admin-1", "night-run", common::BODY, Expiry::SeasonEnd(end))
        .unwrap();
    assert_eq!(r.sign(1, "dep-a").expires_ms, end);
    assert!(r
        .w
        .valid_for("dep-a", "night-run", end - 1)
        .unwrap()
        .is_some());
    assert!(r.w.valid_for("dep-a", "night-run", end).unwrap().is_none());
    r.set(end + 1);
    assert!(r.w.sign(&common::sign_in(1, "dep-b")).is_err());
}

#[test]
fn new_version_follows_the_latest_only_setting() {
    let r = common::rig();
    r.doc(true, 365);
    let old = r.sign(1, "dep-a");
    r.set(NOW + DAY);
    r.w.publish(
        "admin-1",
        "night-run",
        "Nocturne release v2",
        Expiry::Days(365),
    )
    .unwrap();
    let later = NOW + 2 * DAY;
    // Latest-only: the v1 signature no longer counts, but its row and PDF stay.
    assert!(r
        .w
        .valid_for("dep-a", "night-run", later)
        .unwrap()
        .is_none());
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW + 1)
        .unwrap()
        .is_some());
    assert!(r.w.pdf(&old.id).unwrap().len() > 100);
    // Any unexpired: the v1 signature counts again.
    r.w.set_require_latest("admin-1", "night-run", false)
        .unwrap();
    assert_eq!(
        r.w.valid_for("dep-a", "night-run", later)
            .unwrap()
            .unwrap()
            .id,
        old.id
    );
    // Signing v2 satisfies latest-only.
    r.w.set_require_latest("admin-1", "night-run", true)
        .unwrap();
    r.set(later);
    let v2 = r.sign(2, "dep-a");
    assert_eq!(
        r.w.valid_for("dep-a", "night-run", later + 1)
            .unwrap()
            .unwrap()
            .id,
        v2.id
    );
}

#[test]
fn revoked_stops_counting_from_its_time() {
    let r = common::rig();
    r.doc(false, 365);
    let s = r.sign(1, "dep-a");
    r.set(NOW + DAY);
    r.w.revoke("guardian-1", &s.id, "signed in error").unwrap();
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW + 1)
        .unwrap()
        .is_some());
    assert!(r
        .w
        .valid_for("dep-a", "night-run", NOW + DAY)
        .unwrap()
        .is_none());
    assert!(r.w.revoke("guardian-1", &s.id, "again").is_err());
}
