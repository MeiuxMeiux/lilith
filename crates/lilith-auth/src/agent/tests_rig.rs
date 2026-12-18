//! Shared test rig: temp database (rbac + agent tokens), owner + admin + editor,
//! a `usermgr` custom role (can mint, cannot see audit), manual clock, recording hook.

use std::sync::{Arc, Mutex};

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::rbac;
use crate::session::Session;
use crate::webauthn::ManualClock;

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const MIN: i64 = 60 * 1000;
pub(super) const DAY: i64 = 24 * 60 * MIN;

#[derive(Debug, Default)]
pub(super) struct Rec(pub Mutex<Vec<Event>>);

impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct NoAudit;

impl rbac::AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub ag: Agents,
    pub audit: Rec,
    pub owner: Ulid,
    pub admin: Ulid,
    pub editor: Ulid,
    pub usermgr: Ulid,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let (owner, admin, editor, usermgr) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        let a = rbac::create_user(c, &NoAudit, o, "Nocturne Admin", "admin")?;
        let e = rbac::create_user(c, &NoAudit, o, "Nocturne Editor", "editor")?;
        rbac::create_role(c, &NoAudit, o, "usermgr", &[MINT, "content.view"])?;
        let u = rbac::create_user(c, &NoAudit, o, "Nocturne Clerk", "usermgr")?;
        Ok((o, a, e, u))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let ag = Agents::new(Arc::new(clock.clone()));
    #[rustfmt::skip]
    return Rig { dir, store, clock, ag, audit: Rec::default(), owner, admin, editor, usermgr };
}

impl Rig {
    /// A resolved session for `user`, stepped up `ago_ms` before now (None: never).
    pub(super) fn session(&self, user: Ulid, ago_ms: Option<i64>) -> Session {
        let now = self.clock.now_ms();
        Session {
            id: Ulid::new(),
            user,
            now_ms: now,
            step_up_ms: ago_ms.map(|a| now - a),
            presented_csrf: String::new(),
            rotated: None,
        }
    }

    /// Admin mints `scopes` for a day, freshly stepped up.
    pub(super) fn mint(&self, scopes: &[Scope]) -> Minted {
        let s = self.session(self.admin, Some(0));
        self.ag
            .mint(&self.store, &self.audit, &s, "Nocturne bot", scopes, DAY)
            .unwrap()
    }

    pub(super) fn verify(&self, tok: &str, need: Scope) -> Result<Principal> {
        self.ag.verify(&self.store, &self.audit, tok, need)
    }

    pub(super) fn events(&self) -> Vec<Event> {
        self.audit.0.lock().unwrap().clone()
    }

    pub(super) fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
}
