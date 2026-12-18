//! SEC-A7: outstanding sign-in challenges are capped per issuer; expired ones never pass.

use super::softkey::SoftKey;
use super::tests_rig::{enroll, rig, ORIGIN};
use super::*;

#[test]
fn outstanding_cap_per_issuer_frees_on_use_and_on_expiry() {
    let r = rig();
    let mut held = Vec::new();
    for _ in 0..MAX_OUTSTANDING {
        held.push(r.pk.start_sign_in_for(&r.store, "ip:203.0.113.7").unwrap());
    }
    let over = r.pk.start_sign_in_for(&r.store, "ip:203.0.113.7");
    assert!(matches!(over, Err(Error::TooManyChallenges)), "{over:?}");
    assert!(
        r.pk.start_sign_in_for(&r.store, "ip:203.0.113.8").is_ok(),
        "per issuer"
    );
    assert!(r.pk.start_sign_in_for(&r.store, "user:x").is_ok());

    // a consumed challenge (even a failed try) frees its slot
    let mut key = SoftKey::new("k", ORIGIN);
    enroll(&r, &mut key, r.owner).unwrap();
    let (ch, rcr) = held.pop().unwrap();
    r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr)).unwrap();
    assert!(r.pk.start_sign_in_for(&r.store, "ip:203.0.113.7").is_ok());
    assert!(r.pk.start_sign_in_for(&r.store, "ip:203.0.113.7").is_err());

    // expiry frees every slot, and an expired challenge is refused
    r.clock.advance(CHALLENGE_TTL_MS);
    let (old, rcr) = held.pop().unwrap();
    let got = r.pk.finish_sign_in(&r.store, old, &key.sign(&rcr));
    assert!(matches!(got, Err(Error::ChallengeExpired)), "{got:?}");
    assert!(r.pk.start_sign_in_for(&r.store, "ip:203.0.113.7").is_ok());
    let raw: i64 = r
        .store
        .read(|c| {
            c.one::<(i64,)>(
                "SELECT COUNT(*) FROM webauthn_challenges WHERE issued_to LIKE 'ip:%'",
                (),
            )
        })
        .unwrap()
        .0;
    assert_eq!(raw, 0, "only a tagged hash of the issuer is stored");
}
