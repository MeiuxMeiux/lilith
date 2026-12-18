//! SEC-A12: a just-rotated token keeps a short grace, then 401s; it never elevates.

use std::sync::Arc;

use super::tests_rig::{rig, who};
use super::*;

const GRACE: i64 = 10 * 1000;

#[test]
fn old_token_rides_the_grace_after_a_step_up_then_dies() {
    let r = rig();
    assert_eq!(r.s.policy().grace_ms, GRACE, "default grace is 10 s");
    let old = r.sign_in(r.editor);
    let new = r.s.step_up(&r.store, &old.token, who(r.editor)).unwrap();
    assert_eq!(new.id, old.id);
    assert!(r.s.resolve(&r.store, &new.token).unwrap().stepped_up());

    let s =
        r.s.resolve(&r.store, &old.token)
            .expect("in-flight request inside grace");
    assert_eq!(s.id, old.id);
    assert!(!s.stepped_up(), "a grace token never carries step-up");
    assert!(s.rotated.is_none(), "a grace token is never rotated again");
    assert_eq!(s.csrf(), old.csrf, "in-flight forms keep their CSRF");

    r.clock.advance(GRACE - 1);
    assert!(
        r.s.resolve(&r.store, &old.token).is_ok(),
        "last grace millisecond"
    );
    r.clock.advance(1);
    let gone = r.s.resolve(&r.store, &old.token);
    assert!(matches!(gone, Err(Error::Unknown)), "{gone:?}");
    assert!(
        r.s.resolve(&r.store, &new.token).is_ok(),
        "the new token lives on"
    );
}

#[test]
fn a_grace_token_cannot_step_up_or_rotate() {
    let r = rig();
    let old = r.sign_in(r.editor);
    let new = r.s.rotate_now(&r.store, &old.token).unwrap();
    let up = r.s.step_up(&r.store, &old.token, who(r.editor));
    assert!(matches!(up, Err(Error::Grace)), "{up:?}");
    let again = r.s.rotate_now(&r.store, &old.token);
    assert!(matches!(again, Err(Error::Grace)), "{again:?}");
    let s = r.s.resolve(&r.store, &new.token).unwrap();
    assert!(!s.stepped_up(), "the refused step-up recorded nothing");
}

#[test]
fn a_second_rotation_ends_the_first_grace() {
    let r = rig();
    let first = r.sign_in(r.editor);
    let second = r.s.rotate_now(&r.store, &first.token).unwrap();
    let third = r.s.rotate_now(&r.store, &second.token).unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &first.token),
        Err(Error::Unknown)
    ));
    assert!(r.s.resolve(&r.store, &second.token).is_ok());
    assert!(r.s.resolve(&r.store, &third.token).is_ok());
}

#[test]
fn a_privilege_change_rotates_and_the_old_token_cannot_follow_a_second_one() {
    let r = rig();
    let old = r.sign_in(r.editor);
    r.set_role(r.editor, "moderator");
    let s = r.s.resolve(&r.store, &old.token).unwrap();
    let new = s.rotated.expect("privilege change rotates");
    assert!(
        r.s.resolve(&r.store, &old.token).is_ok(),
        "grace after rotation"
    );
    r.set_role(r.editor, "support");
    let stale = r.s.resolve(&r.store, &old.token);
    assert!(matches!(stale, Err(Error::Unknown)), "{stale:?}");
    assert!(r.s.resolve(&r.store, &new.token).unwrap().rotated.is_some());
}

#[test]
fn sign_out_on_a_grace_token_ends_the_session() {
    let r = rig();
    let old = r.sign_in(r.editor);
    let new = r.s.rotate_now(&r.store, &old.token).unwrap();
    r.s.sign_out(&r.store, &old.token).unwrap();
    assert!(r.s.resolve(&r.store, &new.token).is_err());
    assert!(r.s.resolve(&r.store, &old.token).is_err());
}

#[test]
fn grace_is_configurable_and_zero_kills_at_once() {
    let r = rig();
    let policy = Policy {
        grace_ms: 0,
        ..Policy::default()
    };
    let s = Sessions::new(policy, Arc::new(r.clock.clone()));
    let old = s
        .sign_in(&r.store, who(r.editor), "Nocturne laptop", None)
        .unwrap();
    let new = s.rotate_now(&r.store, &old.token).unwrap();
    assert!(matches!(
        s.resolve(&r.store, &old.token),
        Err(Error::Unknown)
    ));
    assert!(s.resolve(&r.store, &new.token).is_ok());
}
