//! Pickup codes at rest (hash only) and the helpers: constant-time equality, normalising.

mod common;

use common::rig;
use lilith_plugin_household::code::{ct_eq, normal, LEN};

#[test]
fn constant_time_equality_and_normalising() {
    assert!(ct_eq(b"abcdef", b"abcdef"));
    assert!(!ct_eq(b"abcdef", b"abcdeg"));
    assert!(!ct_eq(b"abc", b"abcd"));
    assert_eq!(normal(" ab-cd 23 "), "ABCD23");
}

#[test]
fn the_code_is_shown_once_and_only_its_hash_is_kept() {
    let r = rig();
    let (_, code) = r.h.add_pickup("ada", "Mo Nocturne", "aunt").unwrap();
    assert_eq!(code.len(), LEN);
    assert!(code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() && !"01OIL".contains(c)));
    let (h,): (String,) = r
        .store
        .read(|c| c.one("SELECT code_hash FROM household_pickups", []))
        .unwrap();
    assert_eq!(h.len(), 64);
    let files = r.raw();
    assert!(
        !files.windows(LEN).any(|w| w == code.as_bytes()),
        "code on disk"
    );
    let me = r.h.me("ada").unwrap();
    assert!(!me.to_string().contains(&code));
}
