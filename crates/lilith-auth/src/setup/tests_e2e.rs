//! End to end: setup link -> real passkey ceremony (SoftKey) -> owner signed in.

use std::sync::Arc;

use super::tests_rig::{rig, Rig};
use super::*;
use crate::session::{Policy, Sessions};
use crate::webauthn::softkey::SoftKey;

const ORIGIN: &str = "https://nocturne.test";
const OWNERS: &str = "SELECT COUNT(*) FROM users WHERE role = 'owner'";

/// Passkey sign-in with `key`, then a cookie session resolved for one request.
fn sign_in(r: &Rig, key: &mut SoftKey) -> Ulid {
    let (ch, rcr) = r.set.passkeys.start_sign_in(&r.store).unwrap();
    let who = r
        .set
        .passkeys
        .finish_sign_in(&r.store, ch, &key.sign(&rcr))
        .unwrap();
    let s = Sessions::new(Policy::default(), Arc::new(r.clock.clone()));
    let issued = s.sign_in(&r.store, who, "Nocturne laptop", None).unwrap();
    let live = s.resolve(&r.store, &issued.token).unwrap();
    assert_eq!(live.user, who.user);
    who.user
}

#[test]
fn setup_link_full_ceremony_signs_the_owner_in() {
    let r = rig();
    let m = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &m.token, "Nocturne Owner")
        .unwrap();
    let mut key = SoftKey::new("owner", ORIGIN);
    let (owner, pk) = r
        .set
        .finish_setup(&r.store, &r.audit, ch, &key.register(&ccr), "Laptop")
        .unwrap();
    assert!(!r.set.needs_setup(&r.store).unwrap());
    assert_eq!(sign_in(&r, &mut key), owner);
    let done = Event::Completed {
        kind: Kind::Setup,
        id: m.id,
        user: owner,
        passkey: pk,
    };
    assert!(r.events().contains(&done));
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
}

#[test]
fn resume_after_failed_ceremony_keeps_one_owner() {
    let r = rig();
    let a = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &a.token, "Nocturne Owner")
        .unwrap();
    // The browser reports the wrong origin: the ceremony fails, the owner stays bare.
    let mut bad = SoftKey::new("owner", "https://evil.test");
    let got = r
        .set
        .finish_setup(&r.store, &r.audit, ch, &bad.register(&ccr), "Laptop");
    assert!(matches!(got, Err(Error::Passkey(_))), "{got:?}");
    assert!(r.set.needs_setup(&r.store).unwrap());
    let b = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &b.token, "Second Owner")
        .unwrap();
    let mut key = SoftKey::new("owner-2", ORIGIN);
    let (owner, _) = r
        .set
        .finish_setup(&r.store, &r.audit, ch, &key.register(&ccr), "Laptop")
        .unwrap();
    assert_eq!(r.count(OWNERS), 1);
    assert_eq!(r.count("SELECT COUNT(*) FROM users"), 1);
    assert_eq!(sign_in(&r, &mut key), owner);
    // A third link after completion can neither mint nor make another owner.
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
    assert_eq!(r.count(OWNERS), 1);
}
