//! Hecate tests: the last way in is kept, health scores, recovery never signs in.

use super::tests_rig::{add_passkey, rig, Mute, PHRASE};
use super::*;

#[test]
fn last_way_in_is_kept() {
    let r = rig(Policy::default());
    r.pass.set(&r.store, &r.session(true), PHRASE).unwrap();
    assert!(matches!(
        r.pass.remove(&r.store, &r.session(false)),
        Err(Error::StepUp)
    ));
    r.store
        .write(|c| c.execute("UPDATE passkeys SET revoked_at = 'x'", []))
        .unwrap();
    assert!(matches!(
        r.pass.remove(&r.store, &r.session(true)),
        Err(Error::LastWayIn)
    ));
    assert!(r.ways().passphrase, "refused removal keeps the passphrase");
    add_passkey(&r.store, r.owner);
    r.pass.remove(&r.store, &r.session(true)).unwrap();
    assert!(!r.ways().passphrase);
    assert!(matches!(
        r.pass.verify(&r.store, r.owner, PHRASE),
        Err(Error::BadPassphrase)
    ));
}

#[test]
fn health_and_recovery_is_not_a_way_in() {
    let w = |passkeys, passphrase, recovery_left| WaysIn {
        passkeys,
        passphrase,
        recovery_left,
    };
    assert_eq!(w(1, false, 0).health(), 40);
    assert_eq!(w(2, true, 10).health(), 100);
    assert_eq!(
        w(0, true, 10).health(),
        30,
        "a passphrase alone earns nothing"
    );
    assert_eq!(w(0, false, 10).count(), 0, "recovery codes never sign in");
    let r = rig(Policy::default());
    let codes = r
        .setup
        .generate_recovery(&r.store, &Mute, &r.session(true))
        .unwrap();
    assert_eq!(r.ways().recovery_left, 10);
    let before: i64 = r
        .store
        .read(|c| c.one::<(i64,)>("SELECT count(*) FROM sessions", []))
        .unwrap()
        .0;
    assert_eq!(
        r.setup
            .use_recovery(&r.store, &Mute, &codes.codes[0])
            .unwrap(),
        r.owner
    );
    let after: i64 = r
        .store
        .read(|c| c.one::<(i64,)>("SELECT count(*) FROM sessions", []))
        .unwrap()
        .0;
    assert_eq!(
        before, after,
        "using a recovery code must not start a session"
    );
}
