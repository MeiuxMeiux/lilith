//! Test rig: migrated temp database (rbac, passkeys, sessions, devices, members),
//! owner + admin + editor, manual clock, recording hook, SoftKey sign-ups end to end.

use std::sync::{Arc, Mutex};

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::devices::{self, Devices};
use crate::rbac;
use crate::session::{self, Issued, Policy, Session, Sessions};
use crate::webauthn::softkey::SoftKey;
use crate::webauthn::{self, Config, ManualClock, SignIn};

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const ORIGIN: &str = "https://nocturne.test";

/// Records member events in order; ignores rbac and device events.
#[derive(Debug, Default)]
pub(super) struct Rec(pub Mutex<Vec<Event>>);

impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}
macro_rules! ignore {
    ($($t:ident),+) => {$(
        impl $t::AuditHook for Rec {
            fn record(&self, _c: &Conn<'_>, _e: &$t::Event) -> lilith_store::Result<()> {
                Ok(())
            }
        }
    )+};
}
ignore!(rbac, devices);

#[derive(Debug)]
pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub pk: Passkeys,
    pub s: Sessions,
    pub d: Devices,
    pub m: Members,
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
    migs.extend(devices::migrations().unwrap());
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let audit = Rec::default();
    let (owner, admin, editor) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &audit, "Nocturne Owner")?;
        let a = rbac::create_user(c, &audit, o, "Nocturne Admin", "admin")?;
        let e = rbac::create_user(c, &audit, o, "Nocturne Editor", "editor")?;
        Ok((o, a, e))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn webauthn::Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: ORIGIN.parse().unwrap(),
    };
    let pk = Passkeys::new(&cfg, arc.clone()).unwrap();
    let s = Sessions::new(Policy::default(), arc.clone());
    let d = Devices::new(pk.clone(), s.clone(), arc.clone());
    let m = Members::new(pk.clone(), arc);
    #[rustfmt::skip]
    return Rig { _dir: dir, store, clock, pk, s, d, m, audit, owner, admin, editor };
}

pub(super) fn form(handle: &str) -> SignUp {
    SignUp {
        handle: handle.into(),
        display_name: format!("Nocturne {handle}"),
        email: Some(format!("{handle}@nocturne.test")),
    }
}

impl Rig {
    pub(super) fn open(&self) {
        let (m, st) = (&self.m, &self.store);
        m.set_signups(st, &self.audit, self.owner, true).unwrap();
    }

    /// A full public sign-up with a real ceremony; returns `(user, passkey, key)`.
    pub(super) fn signup(&self, handle: &str) -> (Ulid, Ulid, SoftKey) {
        let (ch, ccr) = self
            .m
            .start_signup(&self.store, &self.audit, &form(handle))
            .unwrap();
        let mut key = SoftKey::new(handle, ORIGIN);
        let (user, pk) = self
            .m
            .finish_signup(&self.store, &self.audit, ch, &key.register(&ccr), "Laptop")
            .unwrap();
        (user, pk, key)
    }

    fn assert_with(&self, key: &mut SoftKey) -> Result<SignIn> {
        let (ch, rcr) = self.pk.start_sign_in(&self.store)?;
        Ok(self.pk.finish_sign_in(&self.store, ch, &key.sign(&rcr))?)
    }

    /// Passkey sign-in with `key`, session issued through A2-03 devices.
    pub(super) fn sign_in(&self, key: &mut SoftKey) -> Result<Issued> {
        let who = self.assert_with(key)?;
        Ok(self.d.sign_in(&self.store, who, "Nocturne", None).unwrap())
    }

    /// A resolved session for `key`'s user, stepped up now with a fresh assertion.
    pub(super) fn stepped(&self, key: &mut SoftKey) -> (String, Session) {
        let i = self.sign_in(key).unwrap();
        let who = self.assert_with(key).unwrap();
        let i = self.s.step_up(&self.store, &i.token, who).unwrap();
        let s = self.s.resolve(&self.store, &i.token).unwrap();
        assert!(s.stepped_up());
        (i.token, s)
    }

    pub(super) fn staff(&self, user: Ulid) -> Session {
        let now = self.clock.now_ms();
        #[rustfmt::skip]
        return Session { id: Ulid::new(), user, now_ms: now, step_up_ms: Some(now),
            presented_csrf: String::new(), rotated: None };
    }

    pub(super) fn events(&self) -> Vec<Event> {
        self.audit.0.lock().unwrap().clone()
    }

    pub(super) fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
}
