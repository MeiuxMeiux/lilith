//! Deletion: soft first (sessions die), then an idempotent scrub that keeps the row.

use super::profile::attribution;
use super::tests_rig::rig;
use super::*;
use crate::rbac;

#[test]
fn delete_needs_a_fresh_step_up() {
    let r = rig();
    r.open();
    let (user, _, mut key) = r.signup("lune");
    let i = r.sign_in(&mut key).unwrap();
    let plain = r.s.resolve(&r.store, &i.token).unwrap();
    let got = r.m.delete(&r.store, &r.audit, &plain, user);
    assert!(matches!(got, Err(Error::StepUp)), "{got:?}");
}

#[test]
fn delete_then_scrub_keeps_attribution_and_is_idempotent() {
    let r = rig();
    r.open();
    let (user, _, mut key) = r.signup("lune");
    let other = r.sign_in(&mut key).unwrap();
    let (token, me) = r.stepped(&mut key);
    let job = r.m.delete(&r.store, &r.audit, &me, user).unwrap();
    assert_eq!(
        (job.kind, job.payload.as_str()),
        (SCRUB_JOB, user.to_string().as_str())
    );
    assert_eq!(job.idem_key, user.to_string());
    // Soft: every session is dead, content already reads "deleted user".
    assert!(r.s.resolve(&r.store, &token).is_err());
    assert!(r.s.resolve(&r.store, &other.token).is_err());
    let who = |r: &super::tests_rig::Rig| r.store.read(|c| Ok(attribution(c, user))).unwrap();
    assert_eq!(who(&r).unwrap(), DELETED_NAME);
    assert_eq!(r.m.pending_scrubs(&r.store).unwrap(), vec![user]);
    assert!(r.sign_in(&mut key).is_err(), "removed user cannot sign in");

    r.m.run_scrub_job(&r.store, &r.audit, &job.payload).unwrap();
    let row: (Option<String>, Option<String>, Option<String>, String) = r
        .store
        .read(|c| {
            c.one(
                "SELECT email, handle, bio, status FROM member_profiles WHERE user_id = ?1",
                [user],
            )
        })
        .unwrap();
    assert_eq!(row, (None, None, None, "scrubbed".into()));
    let live = "SELECT COUNT(*) FROM passkeys WHERE revoked_at IS NULL OR credential <> '{}'";
    assert_eq!(r.count(live), 0);
    assert_eq!(
        r.count("SELECT COUNT(*) FROM passkeys WHERE label = 'removed'"),
        1
    );
    // The user row stays, so content still resolves to "deleted user".
    assert_eq!(
        r.count("SELECT COUNT(*) FROM users WHERE display_name = 'deleted user'"),
        1
    );
    assert_eq!(who(&r).unwrap(), DELETED_NAME);
    assert!(r.m.pending_scrubs(&r.store).unwrap().is_empty());
    // Idempotent: a second run (retry, duplicate job) changes nothing.
    assert!(!r.m.scrub(&r.store, &r.audit, user).unwrap());
    r.m.run_scrub_job(&r.store, &r.audit, &job.payload).unwrap();
    let scrubs = r
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Scrubbed { .. }))
        .count();
    assert_eq!(scrubs, 1);
    // The freed handle can be signed up again.
    r.signup("lune");
}

#[test]
fn scrub_refuses_live_members_and_bad_payloads() {
    let r = rig();
    r.open();
    let (user, _, _) = r.signup("lune");
    let got = r.m.scrub(&r.store, &r.audit, user);
    assert!(matches!(got, Err(Error::NotDeleted)), "{got:?}");
    assert!(r.m.run_scrub_job(&r.store, &r.audit, "nope").is_err());
    assert_eq!(r.m.profile(&r.store, user).unwrap().status, "active");
}

#[test]
fn who_may_delete_whom() {
    let r = rig();
    r.open();
    let (a, _, mut ka) = r.signup("lune");
    let (b, _, _) = r.signup("dusk");
    let (_, sa) = r.stepped(&mut ka);
    let got = r.m.delete(&r.store, &r.audit, &sa, b);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    // Staff accounts are not members: this path never removes them.
    let got = r.m.delete(&r.store, &r.audit, &r.staff(r.admin), r.editor);
    assert!(matches!(got, Err(Error::Unknown)), "{got:?}");
    r.m.delete(&r.store, &r.audit, &r.staff(r.admin), b)
        .unwrap();
    let got = r.m.delete(&r.store, &r.audit, &r.staff(r.admin), b);
    assert!(matches!(got, Err(Error::Unknown)), "{got:?}");
    assert_eq!(r.m.profile(&r.store, a).unwrap().status, "active");
}
