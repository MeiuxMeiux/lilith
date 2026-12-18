//! Shared rig for the co-owner tests: migrated temp store, manual clock, recording
//! audit hook, an owner (no passkey: the ceremony path is lilithd's test) and an admin.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use lilith_auth::rbac;
use lilith_auth::setup::{self, AuditHook, Event, Setup};
use lilith_auth::webauthn::{self, Config, ManualClock, Passkeys};
use lilith_store::{migrate, Conn, Store, Ulid};

pub const T0: i64 = 1_790_000_000_000;

#[derive(Default)]
pub struct Rec(pub Mutex<Vec<Event>>);
impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}
impl rbac::AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &rbac::Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(Event::Rbac(e.clone()));
        Ok(())
    }
}

pub struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub set: Setup,
    pub a: Rec,
    pub owner: Ulid,
    pub admin: Ulid,
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(setup::migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn webauthn::Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: "https://nocturne.test".parse().unwrap(),
    };
    let set = Setup::new(Passkeys::new(&cfg, arc.clone()).unwrap(), arc);
    let a = Rec::default();
    let (owner, admin) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &a, "Nocturne Owner")?;
        Ok((o, rbac::create_user(c, &a, o, "Nocturne Admin", "admin")?))
    })
    .unwrap();
    Rig {
        _dir: dir,
        store,
        clock,
        set,
        a,
        owner,
        admin,
    }
}

impl Rig {
    pub fn role(&self, u: Ulid) -> String {
        self.store
            .read(|c| Ok(rbac::role_of(c, u)))
            .unwrap()
            .unwrap()
    }
    pub fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
    pub fn steps(&self) -> Vec<&'static str> {
        let ev = self.a.0.lock().unwrap();
        ev.iter()
            .filter_map(|e| match e {
                Event::OwnerStep(s) => Some(s.step),
                _ => None,
            })
            .collect()
    }
    pub fn mint(&self, actor: Ulid, up: bool) -> setup::Result<setup::Minted> {
        self.set
            .mint_invite(&self.store, &self.a, actor, up, "owner", 60_000)
    }
    /// A second owner, made directly (the ceremony path is lilithd's test).
    pub fn second_owner(&self) -> Ulid {
        let sql = "UPDATE users SET role = 'owner' WHERE id = ?1";
        self.store.write(|c| c.execute(sql, [self.admin])).unwrap();
        self.admin
    }
}
