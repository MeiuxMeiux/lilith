//! W4-09 review lock: one editor at a time on a pending story; the second gets 409 with
//! holder and expiry; the lock expires on the manual clock (no sleeps).
mod common;

use common::*;
use lilith_plugin_desk::lock::LOCK_MS;
use lilith_plugin_desk::{Action, Edit, Error, Kind};

fn pending(r: &Rig) -> String {
    let s = r.desk.pitch(WRITER, Kind::News, "Lock me").unwrap();
    for a in [Action::Accept, Action::Start, Action::Submit] {
        r.desk.act(OWNER, &s.id, a, "").unwrap();
    }
    s.id
}

#[test]
fn second_editor_gets_409_until_expiry() {
    let r = rig("lock_409");
    let id = pending(&r);
    let l = r.desk.lock(ED, &id).unwrap();
    assert_eq!((l.holder.as_str(), l.expires_at), (ED, T0 + LOCK_MS));
    let e = r.desk.lock(ED2, &id).unwrap_err();
    assert_eq!(e.status(), 409);
    match e {
        Error::Locked { holder, expires_at } => {
            assert_eq!((holder.as_str(), expires_at), (ED, T0 + LOCK_MS))
        }
        e => panic!("{e}"),
    }
    let edit = Edit {
        headline: Some("x".into()),
        ..Edit::default()
    };
    assert!(matches!(
        r.desk.edit(ED2, &id, &edit),
        Err(Error::Locked { .. })
    ));
    assert!(matches!(
        r.desk.act(ED2, &id, Action::Return, ""),
        Err(Error::Locked { .. })
    ));
    // The holder may renew; it moves the expiry.
    r.advance(1_000);
    assert_eq!(
        r.desk.lock(ED, &id).unwrap().expires_at,
        T0 + 1_000 + LOCK_MS
    );
    r.advance(LOCK_MS);
    let l = r.desk.lock(ED2, &id).unwrap();
    assert_eq!(l.holder, ED2, "expired lock is free");
    r.desk
        .act(ED2, &id, Action::Return, "fix the lede")
        .unwrap();
}

#[test]
fn unlock_frees_and_only_pending_is_locked() {
    let r = rig("lock_unlock");
    let id = pending(&r);
    r.desk.lock(ED, &id).unwrap();
    assert!(matches!(r.desk.unlock(ED2, &id), Err(Error::Locked { .. })));
    r.desk.unlock(ED, &id).unwrap();
    assert_eq!(r.desk.lock_of(ED2, &id).unwrap(), None);
    r.desk.lock(ED2, &id).unwrap();
    assert_eq!(r.count("desk_locks"), 1, "one row per story, reused");
    let p = r.desk.pitch(WRITER, Kind::News, "Open").unwrap();
    assert!(matches!(r.desk.lock(ED, &p.id), Err(Error::Bad(_))));
    assert!(matches!(
        r.desk.lock(WRITER, &id),
        Err(Error::Forbidden("desk.review"))
    ));
}
