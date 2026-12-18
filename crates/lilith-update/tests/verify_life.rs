//! SEC2-C2: verify caps manifest lifetime (30 days) and refuses future release dates.
mod rig;

use lilith_update::Error;
use rig::{key, manifest, public, raw, sign, NOW};

const DAY: i64 = 86_400;

fn check(released: i64, expires: i64) -> Result<lilith_update::Manifest, Error> {
    let mut m = manifest("v1.2.0");
    m.released = released;
    m.expires = expires;
    let r = raw(&m);
    lilith_update::verify(&r, &sign(&key(1), &r), &[public(&key(1))], "stable", NOW)
}

#[test]
fn thirty_days_exactly_is_accepted() {
    assert!(check(NOW - 60, NOW - 60 + 30 * DAY).is_ok());
}

#[test]
fn longer_than_thirty_days_is_refused() {
    assert_eq!(
        check(NOW - 60, NOW - 60 + 30 * DAY + 1),
        Err(Error::LifeTooLong)
    );
    assert_eq!(check(1, 4_000_000_000), Err(Error::LifeTooLong));
    assert_eq!(check(i64::MIN, NOW + DAY), Err(Error::LifeTooLong));
}

#[test]
fn future_dated_release_is_refused() {
    assert_eq!(check(NOW + 5 * 60 + 1, NOW + DAY), Err(Error::FromFuture));
    assert_eq!(check(NOW + DAY, NOW + 2 * DAY), Err(Error::FromFuture));
}

#[test]
fn release_within_clock_skew_is_accepted() {
    assert!(check(NOW + 5 * 60, NOW + DAY).is_ok());
}
