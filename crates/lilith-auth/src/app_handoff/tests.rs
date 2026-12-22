//! The path that works, and what it leaves behind.

use super::tests_rig::{rig, T0, VERIFIER};
use super::*;

#[test]
fn s256_matches_rfc_7636_appendix_b() {
    assert_eq!(
        s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn start_approve_redeem_gives_a_session_for_the_passkeys_user() {
    let r = rig();
    let req = r.start();
    let link = r.app.approve(&r.store, &r.rec, &req, r.who).unwrap();
    let code = link.strip_prefix("lilith-app://sign-in?code=").unwrap();
    r.clock.advance(59_999);
    let i = r.redeem(code, VERIFIER).unwrap();
    let s = r.sessions.resolve(&r.store, &i.token).unwrap();
    assert_eq!(s.user, r.who.user);
    assert!(
        !s.stepped_up(),
        "a handed-off session starts without step-up"
    );
    let ev = r.rec.0.lock().unwrap().clone();
    assert!(matches!(ev[0], Event::Approved { device, .. } if device == r.who.passkey));
    assert!(matches!(ev[1], Event::Redeemed { session, .. } if session == i.id));
    assert_eq!(ev.len(), 2);
}

#[test]
fn removing_the_passkey_revokes_the_handed_off_session() {
    let r = rig();
    let i = r.redeem(&r.code(), VERIFIER).unwrap();
    assert!(r.sessions.resolve(&r.store, &i.token).is_ok());
    let laptop = r.devices.sign_in(&r.store, r.spare, "laptop", None);
    let up = r
        .sessions
        .step_up(&r.store, &laptop.unwrap().token, r.spare)
        .unwrap();
    let actor = r.sessions.resolve(&r.store, &up.token).unwrap();
    let n = r.devices.remove(&r.store, &r.rec, &actor, r.who.passkey);
    assert_eq!(
        n.unwrap(),
        1,
        "the app's session was started by that passkey"
    );
    assert!(r.sessions.resolve(&r.store, &i.token).is_err());
    assert!(r.sessions.resolve(&r.store, &up.token).is_ok());
}

#[test]
fn only_hashes_are_stored_and_a_row_never_goes_back() {
    let r = rig();
    let req = r.start();
    let link = r.app.approve(&r.store, &r.rec, &req, r.who).unwrap();
    let code = link.split_once("?code=").unwrap().1;
    let q = "SELECT hex(request_hash), hex(code_hash), challenge, code_expires_ms
             FROM app_handoffs";
    let row: (String, String, String, i64) = r.store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(row.3, T0 + 60_000);
    let raw = [hex::encode_upper(&req), hex::encode_upper(code)];
    for (stored, sent) in [(&row.0, &req), (&row.1, &code.to_string())] {
        assert!(!stored.eq_ignore_ascii_case(sent) && !raw.contains(stored));
    }
    assert!(!row.2.contains(VERIFIER));
    r.redeem(code, VERIFIER).unwrap();
    for q in [
        "UPDATE app_handoffs SET used_ms = NULL",
        "UPDATE app_handoffs SET challenge = 'x'",
    ] {
        assert!(r.store.write(|c| c.execute(q, [])).is_err(), "{q}");
    }
    let shown = format!("{:?}", r.app.start(&r.store, &s256(VERIFIER), "x").unwrap());
    assert_eq!(shown, "Started { .. }");
}
