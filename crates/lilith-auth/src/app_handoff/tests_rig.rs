//! Shared test rig: migrated temp database, an owner with two passkeys, manual clock,
//! recording audit hook. Fixture product "Nocturne".

use std::sync::{Arc, Mutex};

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::rbac;
use crate::session::{self, Issued, Sessions};
use crate::webauthn::{self, Config, ManualClock, Passkeys, SignIn};

pub(super) const T0: i64 = 1_790_000_000_000;
/// 64 unreserved characters, as an app would make.
pub(super) const VERIFIER: &str =
    "nocturne-verifier-0123456789-abcdefghijklmnopqrstuvwxyz-ABCDEFGHI";

/// Records rbac (ignored), device and handoff events.
#[derive(Debug, Default)]
pub(super) struct Rec(pub Mutex<Vec<Event>>);

impl rbac::AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}
impl crate::devices::AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, _e: &crate::devices::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}
impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub sessions: Sessions,
    pub devices: Devices,
    pub app: AppHandoff,
    pub rec: Rec,
    pub who: SignIn,
    pub spare: SignIn,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(crate::devices::migrations().unwrap());
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let rec = Rec::default();
    let user = rbac::in_tx(&store, |c| {
        rbac::create_first_owner(c, &rec, "Nocturne Owner")
    })
    .unwrap();
    let key = |label: &str| {
        let id = Ulid::new();
        let q = "INSERT INTO passkeys (id, user_id, label, credential_id, credential)
                 VALUES (?1, ?2, ?3, ?4, '{}')";
        store
            .write(|c| c.execute(q, (id, user, label, id.to_string().into_bytes())))
            .unwrap();
        SignIn { user, passkey: id }
    };
    let (who, spare) = (key("phone"), key("laptop"));
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: "https://nocturne.test".parse().unwrap(),
    };
    let sessions = Sessions::new(session::Policy::default(), arc.clone());
    let pk = Passkeys::new(&cfg, arc.clone()).unwrap();
    let devices = Devices::new(pk, sessions.clone(), arc.clone());
    let app = AppHandoff::new(Policy::default(), arc, devices.clone());
    Rig {
        _dir: dir,
        store,
        clock,
        sessions,
        devices,
        app,
        rec,
        who,
        spare,
    }
}

impl Rig {
    pub(super) fn start(&self) -> String {
        let s = self.app.start(&self.store, &s256(VERIFIER), "ip:192.0.2.7");
        s.unwrap().request
    }

    /// Start + approve with the phone passkey; the one-time code out of the app link.
    pub(super) fn code(&self) -> String {
        let req = self.start();
        let link = self.app.approve(&self.store, &self.rec, &req, self.who);
        let link = link.unwrap();
        link.split_once("?code=").unwrap().1.to_string()
    }

    pub(super) fn redeem(&self, code: &str, verifier: &str) -> Result<Issued> {
        self.app
            .redeem(&self.store, &self.rec, code, verifier, None)
    }

    pub(super) fn sessions_count(&self) -> i64 {
        let q = "SELECT COUNT(*) FROM sessions";
        self.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
    }

    pub(super) fn last(&self) -> Event {
        self.rec.0.lock().unwrap().last().cloned().unwrap()
    }
}
