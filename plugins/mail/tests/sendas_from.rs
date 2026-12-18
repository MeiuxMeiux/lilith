//! Send-as: system mail From is a setting naming an active address.

use crate::common;
mod sendas_fx;

use common::NOW;
use mail::send::from;
use sendas_fx::*;

#[test]
fn system_from_is_a_setting_naming_an_active_address() {
    let fx = fx();
    let fallback = "hello@nocturne.example";
    assert_eq!(from::system(&fx.ctx(), fallback).unwrap(), fallback);
    assert!(!from::set_system(&fx.ctx(), Some("nobody"), NOW).unwrap());
    assert!(from::set_system(&fx.ctx(), Some("Bookings"), NOW).unwrap());
    let f = from::system(&fx.ctx(), fallback).unwrap();
    assert_eq!(f, "\"Bookings\" <bookings@nocturne.example>");
    sql(
        &fx,
        "UPDATE mail_addresses SET active = 0 WHERE local_part = 'bookings'",
    );
    assert_eq!(from::system(&fx.ctx(), fallback).unwrap(), fallback);
}
