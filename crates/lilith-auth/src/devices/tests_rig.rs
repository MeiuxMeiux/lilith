//! Shared test rig: migrated temp database (rbac, passkeys, sessions, devices), owner +
//! admin + editor, manual clock, recording audit hook.

use std::sync::{Arc, Mutex};

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::session::{self, Issued, Policy};
use crate::webauthn::{self, Config, ManualClock, SignIn};

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const MIN: i64 = 60 * 1000;

#[derive(Debug)]
pub(super) struct NoRbacAudit;

impl rbac::AuditHook for NoRbacAudit {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Records every device event, in order.
#[derive(Debug, Default)]
pub(super) struct Rec(pub Mutex<Vec<Event>>);

impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub s: Sessions,
    pub d: Devices,
    pub audit: Rec,
    pub owner: Ulid,
    pub admin: Ulid,
    pub editor: Ulid,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let (owner, admin, editor) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoRbacAudit, "Nocturne Owner")?;
        let a = rbac::create_user(c, &NoRbacAudit, o, "Nocturne Admin", "admin")?;
        let e = rbac::create_user(c, &NoRbacAudit, o, "Nocturne Editor", "editor")?;
        Ok((o, a, e))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn webauthn::Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: "https://nocturne.test".parse().unwrap(),
    };
    let pk = Passkeys::new(&cfg, arc.clone()).unwrap();
    let s = Sessions::new(Policy::default(), arc.clone());
    let d = Devices::new(pk, s.clone(), arc);
    let audit = Rec::default();
    Rig {
        _dir: dir,
        store,
        clock,
        s,
        d,
        audit,
        owner,
        admin,
        editor,
    }
}

impl Rig {
    /// A stored passkey row for `user` (the ceremony itself is A2-02's tests).
    pub(super) fn passkey(&self, user: Ulid, label: &str) -> Ulid {
        let id = Ulid::new();
        self.store
            .write(|c| {
                c.execute(
                    "INSERT INTO passkeys (id, user_id, label, credential_id, credential)
                     VALUES (?1, ?2, ?3, ?4, '{}')",
                    (id, user, label, id.to_string().into_bytes()),
                )
            })
            .unwrap();
        id
    }

    pub(super) fn sign_in(&self, user: Ulid, passkey: Ulid) -> Issued {
        let who = SignIn { user, passkey };
        self.d
            .sign_in(&self.store, who, "Nocturne laptop", None)
            .unwrap()
    }

    /// A resolved session for `user` via `passkey`, stepped up now.
    pub(super) fn stepped(&self, user: Ulid, passkey: Ulid) -> (String, Session) {
        let i = self.sign_in(user, passkey);
        let i = self
            .s
            .step_up(&self.store, &i.token, SignIn { user, passkey })
            .unwrap();
        let s = self.s.resolve(&self.store, &i.token).unwrap();
        assert!(s.stepped_up());
        (i.token, s)
    }

    /// A resolved session for `user` with no step-up.
    pub(super) fn plain(&self, user: Ulid, passkey: Ulid) -> Session {
        let i = self.sign_in(user, passkey);
        self.s.resolve(&self.store, &i.token).unwrap()
    }

    pub(super) fn events(&self) -> Vec<Event> {
        self.audit.0.lock().unwrap().clone()
    }
}
