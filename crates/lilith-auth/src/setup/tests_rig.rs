//! Shared test rig: migrated temp database (rbac, passkeys, setup), manual clock,
//! recording audit hook. Starts empty; `staffed()` adds owner + admin + editor.

use std::sync::{Arc, Mutex};

use lilith_store::{migrate, Conn, Store, Ulid};

use super::*;
use crate::session::{self, Session};
use crate::webauthn::{self, Config, ManualClock};

pub(super) const T0: i64 = 1_790_000_000_000;
pub(super) const MIN: i64 = 60 * 1000;

/// Records every event, in order; `fail` makes the next writes error.
#[derive(Debug, Default)]
pub(super) struct Rec(pub Mutex<Vec<Event>>, pub std::sync::atomic::AtomicBool);

impl AuditHook for Rec {
    fn record(&self, _c: &Conn<'_>, e: &Event) -> lilith_store::Result<()> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(lilith_store::Error::Refused("audit down".into()));
        }
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub set: Setup,
    pub audit: Rec,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn webauthn::Clock> = Arc::new(clock.clone());
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: "https://nocturne.test".parse().unwrap(),
    };
    let pk = Passkeys::new(&cfg, arc.clone()).unwrap();
    Rig {
        _dir: dir,
        store,
        clock,
        set: Setup::new(pk, arc),
        audit: Rec::default(),
    }
}

impl Rig {
    /// Owner (via setup, passkey attached), admin and editor.
    pub(super) fn staffed(&self) -> (Ulid, Ulid, Ulid) {
        let m = self.set.mint_setup(&self.store, &self.audit).unwrap();
        let (ch, _) = self
            .set
            .redeem_setup(&self.store, &self.audit, &m.token, "Nocturne Owner")
            .unwrap();
        let (o, _) = self.complete(Kind::Setup, ch);
        let (a, e) = rbac::in_tx(&self.store, |c| {
            let b = RbacBridge(&self.audit);
            let a = rbac::create_user(c, &b, o, "Nocturne Admin", "admin")?;
            let e = rbac::create_user(c, &b, o, "Nocturne Editor", "editor")?;
            Ok((a, e))
        })
        .unwrap();
        (o, a, e)
    }

    /// Stand-in for a finished ceremony (full ceremonies are A2-02's tests): store a
    /// passkey row for the challenge's user and mark the link or invite done.
    pub(super) fn complete(&self, kind: Kind, challenge: Ulid) -> (Ulid, Ulid) {
        let t = if kind == Kind::Setup {
            "setup_links"
        } else {
            "invites"
        };
        let sql = format!("SELECT id, user_id FROM {t} WHERE challenge_id = ?1");
        let (id, user): (Ulid, Ulid) = self.store.read(|c| c.one(&sql, [challenge])).unwrap();
        let pk = Ulid::new();
        self.store
            .write(|c| {
                c.execute(
                    "INSERT INTO passkeys (id, user_id, label, credential_id, credential)
                     VALUES (?1, ?2, 'Nocturne key', ?3, '{}')",
                    (pk, user, pk.to_string().into_bytes()),
                )?;
                c.execute(&format!("UPDATE {t} SET done_ms = 1 WHERE id = ?1"), [id])
            })
            .unwrap();
        (user, pk)
    }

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

    pub(super) fn events(&self) -> Vec<Event> {
        self.audit.0.lock().unwrap().clone()
    }

    pub(super) fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
}
