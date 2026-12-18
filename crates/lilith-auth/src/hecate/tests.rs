//! Hecate tests: passphrase set/verify/lock/remove, last way in, health, recovery never
//! signs in.

use lilith_store::Ulid;

use super::tests_rig::{rig, PHRASE};
use super::*;

#[test]
fn default_is_on_and_set_needs_step_up() {
    assert!(
        Policy::default().passphrase,
        "passphrase fallback ON by default"
    );
    let r = rig(Policy::default());
    assert!(matches!(
        r.pass.set(&r.store, &r.session(false), PHRASE),
        Err(Error::StepUp)
    ));
    let s = r.session(true);
    r.pass.set(&r.store, &s, PHRASE).unwrap();
    r.pass.verify(&r.store, r.owner, PHRASE).unwrap();
    assert!(matches!(
        r.pass.verify(&r.store, r.owner, "velvet ash and gold"),
        Err(Error::BadPassphrase)
    ));
    let by = r
        .store
        .read(|c| c.one::<(String,)>("SELECT established_by FROM passphrases", []))
        .unwrap()
        .0;
    assert_eq!(by, format!("session:{}", s.id));
    let ways = r.ways();
    assert!(ways.passphrase && ways.count() == 2);
}

#[test]
fn length_nfkc_and_unknown_user() {
    let r = rig(Policy::default());
    assert!(matches!(
        r.pass.set(&r.store, &r.session(true), "short"),
        Err(Error::TooShort(12))
    ));
    assert!(matches!(
        r.pass
            .set(&r.store, &r.session(true), &"x".repeat(MAX_LEN + 1)),
        Err(Error::TooLong)
    ));
    r.pass
        .set(&r.store, &r.session(true), "ｖｅｌｖｅｔ ａｓｈ ｇｉｌｔ")
        .unwrap();
    r.pass.verify(&r.store, r.owner, "velvet ash gilt").unwrap();
    assert!(matches!(
        r.pass.verify(&r.store, Ulid::new(), PHRASE),
        Err(Error::BadPassphrase)
    ));
}

#[test]
fn owner_switch_off_refuses_without_deleting() {
    let mut r = rig(Policy::default());
    r.pass.set(&r.store, &r.session(true), PHRASE).unwrap();
    r.pass.policy.passphrase = false;
    assert!(matches!(
        r.pass.verify(&r.store, r.owner, PHRASE),
        Err(Error::Disabled)
    ));
    assert!(matches!(
        r.pass.set(&r.store, &r.session(true), PHRASE),
        Err(Error::Disabled)
    ));
    r.pass.policy.passphrase = true;
    r.pass.verify(&r.store, r.owner, PHRASE).unwrap();
}

#[test]
fn repeats_lock_then_expire() {
    let r = rig(Policy::default());
    r.pass.set(&r.store, &r.session(true), PHRASE).unwrap();
    for _ in 0..5 {
        assert!(matches!(
            r.pass.verify(&r.store, r.owner, "wrong wrong wrong"),
            Err(Error::BadPassphrase)
        ));
    }
    assert!(matches!(
        r.pass.verify(&r.store, r.owner, PHRASE),
        Err(Error::Locked)
    ));
    r.clock.advance(15 * 60 * 1000 + 1);
    r.pass.verify(&r.store, r.owner, PHRASE).unwrap();
}
