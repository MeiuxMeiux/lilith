//! DD-16 magic links: one use, 15-minute expiry, session fixation, no token in Debug.

mod magic_kit;

use lilith_auth::magic::{Error, Policy};
use magic_kit::{rig, token, MIN};

#[test]
fn link_is_one_use_and_signs_the_member_in() {
    let r = rig(Policy::default());
    let t = token(&r, " guardian@nocturne.TEST ", "198.51.100.7");
    let i = r.mg.redeem(&r.store, &t, "phone", None).unwrap();
    assert_eq!(r.s.resolve(&r.store, &i.token).unwrap().user, r.member);
    let again = r.mg.redeem(&r.store, &t, "phone", None).unwrap_err();
    assert!(matches!(again, Error::Invalid), "reuse refused");
    for bad in ["", "zz", &"a".repeat(64), &t.to_uppercase()] {
        assert!(matches!(
            r.mg.redeem(&r.store, bad, "x", None),
            Err(Error::Invalid)
        ));
    }
    let q =
        r.mg.request(&r.store, "guardian@nocturne.test", "x")
            .unwrap();
    let tk = q.link.clone().unwrap().token;
    assert!(!format!("{q:?}").contains(&tk), "Debug hides tokens");
}

#[test]
fn link_expires_after_fifteen_minutes_and_burns() {
    let r = rig(Policy::default());
    let (late, ok) = (
        token(&r, "guardian@nocturne.test", "a"),
        token(&r, "guardian@nocturne.test", "a"),
    );
    r.clock.advance(15 * MIN);
    assert!(matches!(
        r.mg.redeem(&r.store, &late, "x", None),
        Err(Error::Invalid)
    ));
    r.clock.advance(-MIN);
    assert!(
        matches!(r.mg.redeem(&r.store, &late, "x", None), Err(Error::Invalid)),
        "burned"
    );
    r.mg.redeem(&r.store, &ok, "x", None).unwrap();
}

#[test]
fn redeem_revokes_a_planted_session() {
    let r = rig(Policy::default());
    let planted = r.mg.redeem(
        &r.store,
        &token(&r, "guardian@nocturne.test", "f"),
        "a",
        None,
    );
    let planted = planted.unwrap().token;
    let t = token(&r, "guardian@nocturne.test", "f");
    let fresh = r.mg.redeem(&r.store, &t, "b", Some(&planted)).unwrap();
    assert_ne!(fresh.token, planted);
    assert!(
        r.s.resolve(&r.store, &planted).is_err(),
        "fixated token is dead"
    );
    assert!(r.s.resolve(&r.store, &fresh.token).is_ok());
}
