//! A1: extra role grants, their revoke/scope/expiry and default grants rotate the
//! session (and clear step-up) on the next request; unrelated changes do not.

use std::sync::Arc;

use lilith_auth::rbac::{self, AuditHook, Event, PermDecl};
use lilith_auth::session::{self, Issued, Policy, Session, Sessions};
use lilith_auth::webauthn::{ManualClock, SignIn};
use lilith_store::{migrate, Conn, Store, Ulid};

const T0: i64 = 1_790_000_000_000;
const MIN: i64 = 60 * 1000;
struct NoAudit;
impl AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    store: Store,
    clock: ManualClock,
    s: Sessions,
    owner: Ulid,
    editor: Ulid,
    other: Ulid,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(session::migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let (owner, editor, other) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        let e = rbac::create_user(c, &NoAudit, o, "Nocturne Editor", "editor")?;
        let m = rbac::create_user(c, &NoAudit, o, "Nocturne Member", "member")?;
        rbac::define_scope(c, &NoAudit, o, "site", "nocturne")?;
        Ok((o, e, m))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let s = Sessions::new(Policy::default(), Arc::new(clock.clone()));
    Rig {
        _dir: dir,
        store,
        clock,
        s,
        owner,
        editor,
        other,
    }
}

impl Rig {
    /// Editor signed in and stepped up; returns the live token.
    fn stepped_up_editor(&self) -> String {
        let (user, passkey) = (self.editor, Ulid::new());
        let who = || SignIn { user, passkey };
        let i: Issued = self.s.sign_in(&self.store, who(), "laptop", None).unwrap();
        let t = self.s.step_up(&self.store, &i.token, who()).unwrap().token;
        assert!(self.next(&t).stepped_up());
        t
    }
    fn next(&self, token: &str) -> Session {
        self.s.resolve(&self.store, token).unwrap()
    }
    fn tx<T>(&self, f: impl FnOnce(&Conn<'_>) -> rbac::Result<T>) -> T {
        rbac::in_tx(&self.store, f).unwrap()
    }
    fn grant(&self, user: Ulid, role: &str, exp: Option<i64>) -> Ulid {
        self.tx(|c| rbac::assign_role(c, &NoAudit, self.owner, user, role, None, exp))
    }
    fn plugin(&self, id: &str, role: &str) {
        let (id_, default_roles) = (format!("{id}.read"), vec![role.into()]);
        let d = PermDecl {
            id: id_,
            default_roles,
        };
        self.tx(|c| rbac::register_plugin(c, id, &[d]));
    }
}

/// The next request rotated: new token, step-up cleared, old token dead after its grace.
fn assert_rotated(r: &Rig, token: &str) -> String {
    let s = r.next(token);
    let new = s.rotated.as_ref().expect("rotated").token.clone();
    assert!(s.step_up_ms.is_none() && s.rotated.unwrap().cookie.starts_with("__Host-"));
    let g = r.next(token);
    assert!(g.rotated.is_none() && !g.stepped_up(), "grace");
    r.clock.advance(r.s.policy().grace_ms);
    assert!(r.s.resolve(&r.store, token).is_err(), "old token dies");
    assert!(r.next(&new).rotated.is_none(), "stable afterwards");
    new
}

fn assert_kept(r: &Rig, token: &str) {
    let s = r.next(token);
    assert!(s.rotated.is_none() && s.stepped_up());
}

#[test]
fn extra_admin_grant_rotates_and_clears_step_up() {
    let r = rig();
    let t = r.stepped_up_editor();
    r.grant(r.editor, "admin", None);
    assert_rotated(&r, &t);
}

#[test]
fn revoke_and_rescope_rotate() {
    let r = rig();
    let g = r.grant(r.editor, "moderator", None);
    let t = r.stepped_up_editor();
    r.tx(|c| rbac::scope_grant(c, &NoAudit, r.owner, g, Some(("site", "nocturne"))));
    let t = assert_rotated(&r, &t);
    r.tx(|c| rbac::revoke_grant(c, &NoAudit, r.owner, g));
    assert_rotated(&r, &t);
}

#[test]
fn expiry_drops_out_and_rotates() {
    let r = rig();
    r.grant(r.editor, "moderator", Some(T0 + 3 * MIN));
    let t = r.stepped_up_editor();
    r.clock.advance(2 * MIN);
    assert_kept(&r, &t);
    r.clock.advance(MIN);
    assert_rotated(&r, &t);
}

#[test]
fn default_grant_for_held_role_rotates() {
    let r = rig();
    let t = r.stepped_up_editor();
    r.plugin("nocturne_notes", "editor");
    assert_rotated(&r, &t);
}

#[test]
fn unrelated_changes_do_not_rotate() {
    let r = rig();
    let t = r.stepped_up_editor();
    r.grant(r.other, "admin", None);
    r.plugin("nocturne_chat", "moderator");
    assert_kept(&r, &t);
}
