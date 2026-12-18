//! Shared test rig: migrated temp database, owner + admin + editor, manual clock.

use std::sync::Arc;

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::rbac;
use crate::webauthn::{ManualClock, SignIn};

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const MIN: i64 = 60 * 1000;

/// An audit hook that accepts everything (RBAC is not under test here).
#[derive(Debug)]
pub(super) struct NoAudit;

impl rbac::AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Everything a test needs; keep `_dir` alive for the temp database.
#[derive(Debug)]
pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub s: Sessions,
    pub owner: Ulid,
    pub admin: Ulid,
    pub editor: Ulid,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let (owner, admin, editor) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        let a = rbac::create_user(c, &NoAudit, o, "Nocturne Admin", "admin")?;
        let e = rbac::create_user(c, &NoAudit, o, "Nocturne Editor", "editor")?;
        Ok((o, a, e))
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
        admin,
        editor,
    }
}

/// A passkey assertion for `user` (the ceremony itself is A2-02's tests).
pub(super) fn who(user: Ulid) -> SignIn {
    SignIn {
        user,
        passkey: Ulid::new(),
    }
}

impl Rig {
    pub(super) fn sign_in(&self, user: Ulid) -> Issued {
        self.s
            .sign_in(&self.store, who(user), "Nocturne laptop", None)
            .unwrap()
    }

    pub(super) fn set_role(&self, user: Ulid, role: &str) {
        rbac::in_tx(&self.store, |c| {
            rbac::set_role(c, &NoAudit, self.owner, user, role)
        })
        .unwrap();
    }
}
