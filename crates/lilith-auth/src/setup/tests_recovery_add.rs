//! W3-02b1: a recovery code adds a passkey (never a session), spent only on success.

use super::super::tests_rig::{rig, Rig};
use super::super::*;
use crate::webauthn::softkey::SoftKey;
use crate::webauthn::{self, CHALLENGE_TTL_MS};

const ORIGIN: &str = "https://nocturne.test";

fn by(r: &Rig, pk: Ulid) -> Option<String> {
    let sql = "SELECT established_by FROM passkeys WHERE id = ?1";
    r.store
        .read(|c| c.one::<(Option<String>,)>(sql, [pk]))
        .unwrap()
        .0
}

#[test]
fn setup_passkeys_record_the_setup_token() {
    let r = rig();
    let m = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &m.token, "Nocturne Owner")
        .unwrap();
    let mut key = SoftKey::new("owner", ORIGIN);
    let (_, pk) = r
        .set
        .finish_setup(&r.store, &r.audit, ch, &key.register(&ccr), "Key")
        .unwrap();
    assert_eq!(by(&r, pk), Some(m.id.to_string()));
}

#[test]
fn code_survives_a_failed_finish_and_spends_once_on_success() {
    let r = rig();
    let (_, _, editor) = r.staffed();
    let set = r
        .set
        .generate_recovery(&r.store, &r.audit, &r.session(editor, Some(0)))
        .unwrap();
    let code = &set.codes[0];
    let sessions = r.count("SELECT COUNT(*) FROM sessions");
    let (ch, ccr) = r.set.recovery_add_start(&r.store, code).unwrap();
    let busy = r.set.recovery_add_start(&r.store, code);
    assert!(
        matches!(busy, Err(Error::Passkey(webauthn::Error::Reserved))),
        "{busy:?}"
    );
    let mut evil = SoftKey::new("phone", "https://nocturne.example");
    let bad = r
        .set
        .recovery_add_finish(&r.store, &r.audit, ch, &evil.register(&ccr), "P");
    assert!(matches!(bad, Err(Error::Passkey(_))), "{bad:?}");
    let (ch, ccr) = r.set.recovery_add_start(&r.store, code).unwrap();
    let mut key = SoftKey::new("phone", ORIGIN);
    let (user, pk) = r
        .set
        .recovery_add_finish(&r.store, &r.audit, ch, &key.register(&ccr), "Phone")
        .unwrap();
    assert_eq!(user, editor);
    assert_eq!(by(&r, pk), Some(format!("recovery:{}", set.set)));
    assert_eq!(
        r.count("SELECT COUNT(*) FROM sessions"),
        sessions,
        "no session"
    );
    let again = r.set.recovery_add_start(&r.store, code);
    assert!(matches!(again, Err(Error::BadCode)), "{again:?}");
    let used = r
        .events()
        .iter()
        .filter(|e| matches!(e, Event::RecoveryUsed { .. }))
        .count();
    assert_eq!(used, 1);
}

#[test]
fn an_abandoned_reservation_lapses_and_bad_codes_fail_alike() {
    let r = rig();
    let (owner, ..) = r.staffed();
    let set = r
        .set
        .generate_recovery(&r.store, &r.audit, &r.session(owner, Some(0)))
        .unwrap();
    r.set.recovery_add_start(&r.store, &set.codes[1]).unwrap();
    r.clock.advance(CHALLENGE_TTL_MS);
    r.set.recovery_add_start(&r.store, &set.codes[1]).unwrap();
    for bad in ["ZZZZZ-ZZZZZ-ZZZZZ-ZZZZZ", "short"] {
        let got = r.set.recovery_add_start(&r.store, bad);
        assert!(matches!(got, Err(Error::BadCode)), "{bad}: {got:?}");
    }
    let resp = serde_json::from_value(serde_json::json!({"id": "", "rawId": "",
        "type": "public-key", "response": {"attestationObject": "", "clientDataJSON": ""}}))
    .unwrap();
    let foreign = r
        .set
        .recovery_add_finish(&r.store, &r.audit, Ulid::new(), &resp, "x");
    assert!(
        matches!(foreign, Err(Error::NotYourCeremony)),
        "{foreign:?}"
    );
}
