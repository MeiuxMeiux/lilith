//! Refusals: wrong origin, UV=false, RS256, wrong ceremony, removed user, bad config.

use std::sync::Arc;

use webauthn_rs::prelude::WebauthnError;

use super::softkey::SoftKey;
use super::tests_rig::{enroll, rig, NoAudit, ORIGIN};
use super::*;
use crate::rbac;

#[test]
fn wrong_origin_fails_and_burns_the_challenge() {
    let r = rig();
    let mut evil = SoftKey::new("owner-key", "https://nocturne.example");
    let (ch, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let reg = evil.register(&ccr);
    let got = r.pk.finish_registration(&r.store, ch, &reg, "a");
    assert!(
        matches!(got, Err(Error::Rejected(WebauthnError::InvalidRPOrigin))),
        "{got:?}"
    );
    evil.origin = ORIGIN.into();
    let retry =
        r.pk.finish_registration(&r.store, ch, &evil.register(&ccr), "a");
    assert!(matches!(retry, Err(Error::ChallengeUsed)), "{retry:?}");

    let mut key = SoftKey::new("owner-key", ORIGIN);
    enroll(&r, &mut key, r.owner).unwrap();
    key.origin = "https://nocturne.example".into();
    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let got = r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr));
    assert!(
        matches!(got, Err(Error::Rejected(WebauthnError::InvalidRPOrigin))),
        "{got:?}"
    );
}

#[test]
fn uv_false_fails() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    key.uv = false;
    let got = enroll(&r, &mut key, r.owner);
    assert!(
        matches!(got, Err(Error::Rejected(WebauthnError::UserNotVerified))),
        "{got:?}"
    );

    key.uv = true;
    enroll(&r, &mut key, r.owner).unwrap();
    key.uv = false;
    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let got = r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr));
    assert!(
        matches!(got, Err(Error::Rejected(WebauthnError::UserNotVerified))),
        "{got:?}"
    );
}

#[test]
fn rs256_credential_is_refused() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    key.alg = -257;
    let got = enroll(&r, &mut key, r.owner);
    let alg = WebauthnError::CredentialAlteredAlgFromRequest;
    assert!(
        matches!(got, Err(Error::Rejected(ref e)) if e.to_string() == alg.to_string()),
        "{got:?}"
    );
}

#[test]
fn challenge_is_bound_to_its_ceremony() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let (ch, _rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let (_, ccr) = r.pk.start_registration(&r.store, r.owner).unwrap();
    let got =
        r.pk.finish_registration(&r.store, ch, &key.register(&ccr), "a");
    assert!(matches!(got, Err(Error::WrongCeremony)), "{got:?}");
    let unknown =
        r.pk.finish_registration(&r.store, Ulid::new(), &key.register(&ccr), "a");
    assert!(
        matches!(unknown, Err(Error::UnknownChallenge)),
        "{unknown:?}"
    );
    let bad =
        r.pk.finish_registration(&r.store, ch, &key.register(&ccr), "  ");
    assert!(matches!(bad, Err(Error::BadLabel)), "{bad:?}");
}

#[test]
fn removed_user_cannot_register_or_sign_in() {
    let r = rig();
    let ed = rbac::in_tx(&r.store, |c| {
        rbac::create_user(c, &NoAudit, r.owner, "Nocturne Editor", "editor")
    })
    .unwrap();
    let mut key = SoftKey::new("editor-key", ORIGIN);
    enroll(&r, &mut key, ed).unwrap();
    rbac::in_tx(&r.store, |c| rbac::remove_user(c, &NoAudit, r.owner, ed)).unwrap();
    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    let got = r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr));
    assert!(matches!(got, Err(Error::UnknownCredential)), "{got:?}");
    let got = r.pk.start_registration(&r.store, ed);
    assert!(
        matches!(got, Err(Error::UnknownUser(u)) if u == ed),
        "{got:?}"
    );
}

#[test]
fn rp_id_must_match_origin() {
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: "https://other.example".parse().unwrap(),
    };
    let got = Passkeys::new(&cfg, Arc::new(SystemClock));
    assert!(matches!(got, Err(Error::Config(_))));
}
