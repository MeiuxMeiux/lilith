//! Public sign-up: off by default, live switch, full SoftKey ceremony, handle clashes.

use super::tests_rig::{form, rig, ORIGIN};
use super::*;
use crate::rbac;
use crate::webauthn::softkey::SoftKey;

const USERS: &str = "SELECT COUNT(*) FROM users";

#[test]
fn signups_are_off_by_default() {
    let r = rig();
    assert!(!r.store.read(|c| Ok(signups_open(c))).unwrap().unwrap());
    let got = r.m.start_signup(&r.store, &r.audit, &form("lune"));
    assert!(matches!(got, Err(Error::SignupsClosed)), "{got:?}");
    assert_eq!(r.count(USERS), 3);
    assert_eq!(r.count("SELECT COUNT(*) FROM member_profiles"), 0);
}

#[test]
fn open_signup_runs_end_to_end_and_signs_in() {
    let r = rig();
    r.open();
    let (user, pk, mut key) = r.signup("lune");
    let issued = r.sign_in(&mut key).unwrap();
    let live = r.s.resolve(&r.store, &issued.token).unwrap();
    assert_eq!(live.user, user);
    let role = r
        .store
        .read(|c| Ok(rbac::role_of(c, user)))
        .unwrap()
        .unwrap();
    assert_eq!(role, MEMBER);
    let p = r.m.profile(&r.store, user).unwrap();
    assert_eq!(
        (p.handle.as_deref(), p.status.as_str()),
        (Some("lune"), "active")
    );
    let ev = r.events();
    assert!(ev.contains(&Event::SignupsSet {
        actor: r.owner,
        open: true
    }));
    assert!(ev.contains(&Event::SignupCompleted { user, passkey: pk }));
    // No event carries the email.
    assert!(!format!("{ev:?}").contains("@nocturne.test"));
}

#[test]
fn closing_between_start_and_finish_refuses_finish() {
    let r = rig();
    r.open();
    let (ch, ccr) = r.m.start_signup(&r.store, &r.audit, &form("lune")).unwrap();
    r.m.set_signups(&r.store, &r.audit, r.admin, false).unwrap();
    let mut key = SoftKey::new("lune", ORIGIN);
    let got =
        r.m.finish_signup(&r.store, &r.audit, ch, &key.register(&ccr), "Laptop");
    assert!(matches!(got, Err(Error::SignupsClosed)), "{got:?}");
    assert_eq!(r.count("SELECT COUNT(*) FROM passkeys"), 0);
}

#[test]
fn only_settings_edit_flips_the_switch() {
    let r = rig();
    let got = r.m.set_signups(&r.store, &r.audit, r.editor, true);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    r.open();
    let (member, _, _) = r.signup("lune");
    let got = r.m.set_signups(&r.store, &r.audit, member, false);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    assert!(r.store.read(|c| Ok(signups_open(c))).unwrap().unwrap());
}

#[test]
fn taken_and_confusable_handles_are_refused() {
    let r = rig();
    r.open();
    r.signup("nocturne");
    for h in ["nocturne", "NOCTURNE", "n0cturne", "nocturn3", "noc_turne"] {
        let got = r.m.start_signup(&r.store, &r.audit, &form(h));
        assert!(matches!(got, Err(Error::HandleTaken)), "{h}: {got:?}");
    }
    let got = r.m.start_signup(&r.store, &r.audit, &form("adm1n"));
    assert!(matches!(got, Err(Error::Reserved)), "{got:?}");
    let mut bad = form("lune");
    bad.email = Some("not an email".into());
    let got = r.m.start_signup(&r.store, &r.audit, &bad);
    assert!(matches!(got, Err(Error::BadEmail)), "{got:?}");
    assert_eq!(r.count(USERS), 4);
}

#[test]
fn an_unfinished_signup_frees_its_handle_after_the_pending_window() {
    let r = rig();
    r.open();
    r.m.start_signup(&r.store, &r.audit, &form("lune")).unwrap();
    let got = r.m.start_signup(&r.store, &r.audit, &form("lune"));
    assert!(matches!(got, Err(Error::HandleTaken)), "{got:?}");
    r.clock.advance(PENDING_MS);
    let (user, _, _) = r.signup("lune");
    assert_eq!(
        r.count("SELECT COUNT(*) FROM member_profiles WHERE status = 'abandoned'"),
        1
    );
    assert_eq!(
        r.m.profile(&r.store, user).unwrap().handle.as_deref(),
        Some("lune")
    );
}
