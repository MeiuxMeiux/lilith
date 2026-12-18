//! Shared rig for the DD-16 magic-link tests: migrated temp db, owner, admin and one
//! active member (Nocturne), manual clock.
#![allow(dead_code)]

use std::sync::Arc;

use lilith_auth::magic::{self, Magic, Policy};
use lilith_auth::rbac::{self, AuditHook, Event};
use lilith_auth::session::{self, Sessions};
use lilith_auth::{members, webauthn};
use lilith_store::{migrate, Conn, Store, Ulid};
use webauthn::ManualClock;

pub const T0: i64 = 1_790_000_000_000;
pub const MIN: i64 = 60 * 1000;
pub struct NoAudit;
impl AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

pub struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub s: Sessions,
    pub mg: Magic,
    pub member: Ulid,
}

pub fn rig(policy: Policy) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(members::migrations().unwrap());
    migs.extend(magic::migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let member = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        let a = rbac::create_user(c, &NoAudit, o, "Nocturne Admin", "admin")?;
        let m = rbac::create_user(c, &NoAudit, o, "Nocturne Guardian", "member")?;
        let q = "INSERT INTO member_profiles (user_id, email, status, created_ms)
                 VALUES (?1, ?2, 'active', 0)";
        c.execute(q, (m, "Guardian@Nocturne.test"))?;
        c.execute(q, (a, "admin@nocturne.test"))?;
        Ok(m)
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let s = Sessions::new(session::Policy::default(), Arc::new(clock.clone()));
    let mg = Magic::new(policy, Arc::new(clock.clone()), s.clone());
    Rig {
        _dir: dir,
        store,
        clock,
        s,
        mg,
        member,
    }
}

pub fn rows(r: &Rig) -> i64 {
    let q = "SELECT COUNT(*) FROM magic_links";
    r.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

pub fn token(r: &Rig, addr: &str, ip: &str) -> String {
    r.mg.request(&r.store, addr, ip)
        .unwrap()
        .link
        .unwrap()
        .token
}
