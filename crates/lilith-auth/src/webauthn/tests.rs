//! Full ceremonies with the software passkey (temp-dir databases only).

use webauthn_rs_proto::{ResidentKeyRequirement, UserVerificationPolicy};

use super::softkey::SoftKey;
use super::tests_rig::{rig, ORIGIN};
use super::*;

#[test]
fn full_ceremony_identifies_the_user() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let (ch, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let sel = ccr.public_key.authenticator_selection.as_ref().unwrap();
    assert!(sel.require_resident_key);
    assert_eq!(sel.resident_key, Some(ResidentKeyRequirement::Required));
    assert_eq!(sel.user_verification, UserVerificationPolicy::Required);
    let algs: Vec<i64> = ccr
        .public_key
        .pub_key_cred_params
        .iter()
        .map(|p| p.alg)
        .collect();
    assert_eq!(algs, vec![-7], "ES256 only");
    let reg = key.register(&ccr);
    let passkey =
        r.pk.finish_registration(&r.store, ch, &reg, " Nocturne laptop ")
            .unwrap();

    for _ in 0..2 {
        let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
        assert_eq!(
            rcr.public_key.user_verification,
            UserVerificationPolicy::Required
        );
        let got = r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr)).unwrap();
        assert_eq!(
            got,
            SignIn {
                user: r.owner,
                passkey
            }
        );
    }
    let (label, used): (String, Option<String>) = r
        .store
        .read(|c| {
            c.one(
                "SELECT label, last_used_at FROM passkeys WHERE id = ?1",
                [passkey],
            )
        })
        .unwrap();
    assert_eq!(label, "Nocturne laptop");
    assert!(used.is_some());
}

#[test]
fn replayed_challenges_fail() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let (ch, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let reg = key.register(&ccr);
    r.pk.finish_registration(&r.store, ch, &reg, "a").unwrap();
    let again = r.pk.finish_registration(&r.store, ch, &reg, "a");
    assert!(matches!(again, Err(Error::ChallengeUsed)), "{again:?}");

    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let assertion = key.sign(&rcr);
    r.pk.finish_sign_in(&r.store, ch, &assertion).unwrap();
    let again = r.pk.finish_sign_in(&r.store, ch, &assertion);
    assert!(matches!(again, Err(Error::ChallengeUsed)), "{again:?}");
    let state: String = r
        .store
        .read(|c| c.one::<(String,)>("SELECT state FROM webauthn_challenges WHERE id = ?1", [ch]))
        .unwrap()
        .0;
    assert!(state.is_empty(), "consumed state is blanked");
}

#[test]
fn expired_challenges_fail() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let (ch, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let reg = key.register(&ccr);
    r.clock.advance(CHALLENGE_TTL_MS);
    let late = r.pk.finish_registration(&r.store, ch, &reg, "a");
    assert!(matches!(late, Err(Error::ChallengeExpired)), "{late:?}");

    let (ch, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let reg = key.register(&ccr);
    r.clock.advance(CHALLENGE_TTL_MS - 1);
    r.pk.finish_registration(&r.store, ch, &reg, "a")
        .expect("just in time");

    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let assertion = key.sign(&rcr);
    r.clock.advance(CHALLENGE_TTL_MS + 1);
    let late = r.pk.finish_sign_in(&r.store, ch, &assertion);
    assert!(matches!(late, Err(Error::ChallengeExpired)), "{late:?}");
}
