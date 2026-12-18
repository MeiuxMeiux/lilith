//! Hecate test rig: migrated temp db, an owner made through setup with one passkey row.

use std::sync::Arc;

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::session::Session;
use crate::setup::{self, AuditHook, Event, Setup};
use crate::webauthn::{self, Clock, Config, ManualClock, Passkeys};
use crate::{rbac, session};

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const PHRASE: &str = "velvet ash and gilt";

pub(super) struct Mute;
impl AuditHook for Mute {
    fn record(&self, _c: &Conn<'_>, _e: &Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub setup: Setup,
    pub pass: Passphrases,
    pub owner: Ulid,
}

pub(super) fn rig(policy: Policy) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vesper.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(setup::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "vesper.test".into(),
        rp_name: "Vesper".into(),
        origin: "https://vesper.test".parse().unwrap(),
    };
    let setup = Setup::new(Passkeys::new(&cfg, arc.clone()).unwrap(), arc.clone());
    let m = setup.mint_setup(&store, &Mute).unwrap();
    let (_, _) = setup
        .redeem_setup(&store, &Mute, &m.token, "Vesper Owner")
        .unwrap();
    let owner: Ulid = store
        .read(|c| c.one::<(Ulid,)>("SELECT user_id FROM setup_links", []))
        .unwrap()
        .0;
    add_passkey(&store, owner);
    let pass = Passphrases::new(policy, arc);
    Rig {
        _dir: dir,
        store,
        clock,
        setup,
        pass,
        owner,
    }
}

pub(super) fn add_passkey(store: &Store, user: Ulid) -> Ulid {
    let pk = Ulid::new();
    let sql = "INSERT INTO passkeys (id, user_id, label, credential_id, credential) VALUES (?1, ?2, 'k', ?3, '{}')";
    store
        .write(|c| c.execute(sql, (pk, user, pk.to_string().into_bytes())))
        .unwrap();
    pk
}

impl Rig {
    pub(super) fn session(&self, stepped: bool) -> Session {
        let now = self.clock.now_ms();
        Session {
            id: Ulid::new(),
            user: self.owner,
            now_ms: now,
            step_up_ms: stepped.then_some(now),
            presented_csrf: String::new(),
            rotated: None,
        }
    }
    pub(super) fn ways(&self) -> WaysIn {
        self.store.read(|c| ways_in(c, self.owner)).unwrap()
    }
}
