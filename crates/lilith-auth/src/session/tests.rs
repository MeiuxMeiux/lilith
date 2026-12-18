//! Core session behaviour: cookie shape, hashing, expiry, rotation, step-up, revoke.

use super::tests_rig::*;
use super::*;

#[test]
fn cookie_is_host_prefixed_httponly_secure_lax_without_domain() {
    let r = rig();
    let i = r.sign_in(r.editor);
    assert!(i.cookie.starts_with(&format!("{COOKIE}={}", i.token)));
    assert!(COOKIE.starts_with("__Host-"));
    for part in [
        "; Path=/",
        "; Secure",
        "; HttpOnly",
        "; SameSite=Lax",
        "; Max-Age=43200",
    ] {
        assert!(i.cookie.contains(part), "{part} missing from {}", i.cookie);
    }
    assert!(!i.cookie.to_ascii_lowercase().contains("domain"));
    assert!(
        !format!("{i:?}").contains(&i.token),
        "Debug leaks the token"
    );
    assert_eq!(
        from_cookie_header(&format!("a=b; {COOKIE}={}", i.token)),
        Some(&*i.token)
    );
}

#[test]
fn only_a_hash_is_stored_and_csrf_differs_from_it() {
    let r = rig();
    let i = r.sign_in(r.editor);
    let (h,): (Vec<u8>,) = r
        .store
        .read(|c| c.one("SELECT token_hash FROM sessions WHERE id = ?1", [i.id]))
        .unwrap();
    assert_eq!(h.len(), 32);
    assert_ne!(hex::encode(&h), i.token);
    assert_ne!(hex::encode(&h), i.csrf);
    assert_eq!(i.csrf, csrf_for(&i.token));
}

#[test]
fn idle_expiry() {
    let r = rig();
    let i = r.sign_in(r.editor);
    r.clock.advance(29 * MIN);
    r.s.resolve(&r.store, &i.token).unwrap();
    r.clock.advance(29 * MIN);
    r.s.resolve(&r.store, &i.token).unwrap();
    r.clock.advance(30 * MIN);
    assert!(matches!(r.s.resolve(&r.store, &i.token), Err(Error::Idle)));
}

#[test]
fn absolute_expiry_survives_activity_and_rotation() {
    let r = rig();
    let mut tok = r.sign_in(r.editor).token;
    for _ in 0..(12 * 60 / 20 - 1) {
        r.clock.advance(20 * MIN);
        tok = r.s.rotate_now(&r.store, &tok).unwrap().token;
    }
    r.clock.advance(20 * MIN);
    assert!(matches!(r.s.resolve(&r.store, &tok), Err(Error::Absolute)));
}

#[test]
fn privilege_change_rotates_and_kills_old_token() {
    let r = rig();
    let old = r.sign_in(r.admin);
    let up = r.s.step_up(&r.store, &old.token, who(r.admin)).unwrap();
    r.set_role(r.admin, "editor");
    let s = r.s.resolve(&r.store, &up.token).unwrap();
    let new = s.rotated.clone().expect("role change must rotate");
    assert_eq!(s.step_up_ms, None, "privilege change clears step-up");
    assert!(!s.stepped_up());
    let graced = r.s.resolve(&r.store, &up.token).expect("SEC-A12 grace");
    assert!(!graced.stepped_up() && graced.rotated.is_none());
    r.clock.advance(r.s.policy().grace_ms);
    assert!(matches!(
        r.s.resolve(&r.store, &up.token),
        Err(Error::Unknown)
    ));
    let again = r.s.resolve(&r.store, &new.token).unwrap();
    assert!(again.rotated.is_none());
    assert_eq!(again.id, old.id);
}

#[test]
fn step_up_records_time_rotates_and_expires_after_five_minutes() {
    let r = rig();
    let i = r.sign_in(r.owner);
    assert!(!r.s.resolve(&r.store, &i.token).unwrap().stepped_up());
    let up = r.s.step_up(&r.store, &i.token, who(r.owner)).unwrap();
    let graced = r.s.resolve(&r.store, &i.token).expect("SEC-A12 grace");
    assert!(!graced.stepped_up(), "the pre-step-up token never elevates");
    r.clock.advance(r.s.policy().grace_ms);
    assert!(matches!(
        r.s.resolve(&r.store, &i.token),
        Err(Error::Unknown)
    ));
    r.clock.advance(5 * MIN - 1 - r.s.policy().grace_ms);
    assert!(r.s.resolve(&r.store, &up.token).unwrap().stepped_up());
    r.clock.advance(1);
    assert!(!r.s.resolve(&r.store, &up.token).unwrap().stepped_up());
}

#[test]
fn step_up_by_another_user_is_refused() {
    let r = rig();
    let i = r.sign_in(r.editor);
    let e = r.s.step_up(&r.store, &i.token, who(r.owner));
    assert!(matches!(e, Err(Error::WrongUser)));
}

#[test]
fn setup_mark_steps_up_once_for_five_minutes_and_skips_revoked() {
    let r = rig();
    let i = r.sign_in(r.owner);
    r.s.mark_setup_step_up(&r.store, i.id).unwrap();
    let s = r.s.resolve(&r.store, &i.token).unwrap();
    assert!(
        s.stepped_up() && s.rotated.is_none(),
        "same cookie, stepped up"
    );
    r.clock.advance(5 * MIN);
    r.s.mark_setup_step_up(&r.store, i.id).unwrap(); // never re-arms an old mark
    assert!(!r.s.resolve(&r.store, &i.token).unwrap().stepped_up());
    let gone = r.sign_in(r.owner);
    r.s.sign_out(&r.store, &gone.token).unwrap();
    r.s.mark_setup_step_up(&r.store, gone.id).unwrap();
    let (t,): (Option<i64>,) = r
        .store
        .read(|c| c.one("SELECT step_up_ms FROM sessions WHERE id = ?1", [gone.id]))
        .unwrap();
    assert!(t.is_none(), "a revoked session is never marked");
}
