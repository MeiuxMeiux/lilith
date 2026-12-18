//! User, role-change and owner-safety tests (temp-dir databases only).

use std::sync::Mutex;

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;

/// Records every event; `fail` makes it refuse (to prove rollback).
#[derive(Debug, Default)]
pub(super) struct Rec {
    pub events: Mutex<Vec<Event>>,
    pub fail: bool,
}

impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        if self.fail {
            return Err(lilith_store::Error::Refused("audit down".into()));
        }
        self.events.lock().unwrap().push(e.clone());
        Ok(())
    }
}

/// A migrated temp database with one owner ("Nocturne Owner").
pub(super) fn setup() -> (tempfile::TempDir, Store, Rec, Ulid) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    migrate::run(&path, &migrations().unwrap()).unwrap();
    let store = Store::open(&path).unwrap();
    let rec = Rec::default();
    let owner = in_tx(&store, |c| create_first_owner(c, &rec, "Nocturne Owner")).unwrap();
    (dir, store, rec, owner)
}

fn add(s: &Store, h: &Rec, actor: Ulid, role: &str) -> Result<Ulid> {
    in_tx(s, |c| create_user(c, h, actor, "Nocturne Reader", role))
}

fn may(s: &Store, user: Ulid, perm: &str) -> bool {
    s.read(|c| Ok(can(c, user, perm))).unwrap().unwrap()
}

#[test]
fn role_change_applies_on_next_authorize() {
    let (_d, s, h, owner) = setup();
    let u = add(&s, &h, owner, "member").unwrap();
    let denied = s.read(|c| Ok(authorize(c, u, "content.edit"))).unwrap();
    assert!(matches!(denied, Err(Error::Forbidden(p)) if p == "content.edit"));
    in_tx(&s, |c| set_role(c, &h, owner, u, "editor")).unwrap();
    assert!(may(&s, u, "content.edit"), "no re-login needed");
    in_tx(&s, |c| set_role(c, &h, owner, u, "member")).unwrap();
    assert!(!may(&s, u, "content.edit"));
    let ev = h.events.lock().unwrap();
    assert!(ev.contains(&Event::RoleChanged {
        actor: owner,
        user: u,
        from: "editor".into(),
        to: "member".into()
    }));
}

#[test]
fn non_owner_cannot_touch_owners() {
    let (_d, s, h, owner) = setup();
    let admin = add(&s, &h, owner, "admin").unwrap();
    let m = add(&s, &h, admin, "member").unwrap();
    let e = add(&s, &h, admin, "owner").unwrap_err();
    assert!(matches!(e, Error::OwnerOnly));
    let e = in_tx(&s, |c| set_role(c, &h, admin, m, OWNER)).unwrap_err();
    assert!(matches!(e, Error::OwnerOnly), "grant");
    let e = in_tx(&s, |c| set_role(c, &h, admin, owner, "member")).unwrap_err();
    assert!(matches!(e, Error::OwnerOnly), "demote");
    let e = in_tx(&s, |c| remove_user(c, &h, admin, owner)).unwrap_err();
    assert!(matches!(e, Error::OwnerOnly), "remove");
    assert!(
        may(&s, owner, "settings.passphrase"),
        "owner * holds registered perms"
    );
    assert!(
        !may(&s, owner, "anything.at_all"),
        "but no unregistered one"
    );
    let e = in_tx(&s, |c| remove_user(c, &h, m, admin)).unwrap_err();
    assert!(
        matches!(e, Error::Forbidden(_)),
        "member lacks users.manage"
    );
}

#[test]
fn last_owner_is_kept() {
    let (_d, s, h, owner) = setup();
    let e = in_tx(&s, |c| set_role(c, &h, owner, owner, "admin")).unwrap_err();
    assert!(matches!(e, Error::LastOwner));
    let e = in_tx(&s, |c| remove_user(c, &h, owner, owner)).unwrap_err();
    assert!(matches!(e, Error::LastOwner));
    let two = add(&s, &h, owner, OWNER).unwrap();
    in_tx(&s, |c| set_role(c, &h, two, owner, "admin")).unwrap();
    let e = in_tx(&s, |c| remove_user(c, &h, two, two)).unwrap_err();
    assert!(matches!(e, Error::LastOwner));
    assert_eq!(s.read(|c| Ok(role_of(c, two))).unwrap().unwrap(), OWNER);
}

#[test]
fn removed_user_is_soft_deleted_and_powerless() {
    let (_d, s, h, owner) = setup();
    let u = add(&s, &h, owner, "editor").unwrap();
    in_tx(&s, |c| remove_user(c, &h, owner, u)).unwrap();
    assert!(!may(&s, u, "content.view"));
    let gone = s
        .read(|c| Ok(lilith_store::soft::is_deleted(c, "users", u)))
        .unwrap();
    assert!(gone.unwrap(), "row kept, deleted_at set");
    let e = in_tx(&s, |c| set_role(c, &h, owner, u, "admin")).unwrap_err();
    assert!(matches!(e, Error::UnknownUser(_)));
    let e = in_tx(&s, |c| create_first_owner(c, &h, "Second")).unwrap_err();
    assert!(matches!(e, Error::NotEmpty));
}

#[test]
fn failing_audit_rolls_the_change_back() {
    let (_d, s, h, owner) = setup();
    let u = add(&s, &h, owner, "member").unwrap();
    let down = Rec {
        fail: true,
        ..Rec::default()
    };
    let e = in_tx(&s, |c| set_role(c, &down, owner, u, "admin")).unwrap_err();
    assert!(matches!(e, Error::Store(_)));
    assert_eq!(s.read(|c| Ok(role_of(c, u))).unwrap().unwrap(), "member");
    let n = h.events.lock().unwrap().len();
    assert_eq!(n, 2, "first owner + member created");
}

#[test]
fn bad_input_is_refused() {
    let (_d, s, h, owner) = setup();
    let e = add(&s, &h, owner, "wizard").unwrap_err();
    assert!(matches!(e, Error::UnknownRole(_)));
    let e = in_tx(&s, |c| create_user(c, &h, owner, "  ", "member")).unwrap_err();
    assert!(matches!(e, Error::Invalid(_)));
    let e = in_tx(&s, |c| set_role(c, &h, owner, Ulid::new(), "member")).unwrap_err();
    assert!(matches!(e, Error::UnknownUser(_)));
}
