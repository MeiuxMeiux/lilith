//! Auth for switch tests: rbac + session tables in the fixture database, an owner and
//! an editor, a manual clock, sessions without a passkey ceremony, and an audit hook
//! writing to a test table (`nocturne_audit`).

use std::path::Path;
use std::sync::Arc;

use lilith_auth::rbac;
use lilith_auth::session::{self, Policy, Session, Sessions};
use lilith_auth::webauthn::{ManualClock, SignIn};
use lilith_plugin_backups::{SwitchAudit, SwitchChange, SWITCH_ACTION};
use lilith_storage::sha256_hex;
use lilith_store::migrate::{self, Migration};
use lilith_store::{params, Conn, Store, Ulid};

use super::Fixture;

pub const T0: i64 = 1_790_000_000_000;
const AUDIT: &str = "CREATE TABLE IF NOT EXISTS nocturne_audit (
    actor TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL, data TEXT NOT NULL);";

struct NoRbacAudit;

impl rbac::AuditHook for NoRbacAudit {
    fn record(&self, _: &Conn<'_>, _: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Records `backups.switch` rows into `nocturne_audit`.
pub struct TestAudit;

impl SwitchAudit for TestAudit {
    fn record(&self, c: &Conn<'_>, ch: &SwitchChange<'_>) -> lilith_store::Result<()> {
        let data = format!("{}|{}|{}", ch.old_path, ch.new_path, ch.new_sha256);
        c.execute(
            "INSERT INTO nocturne_audit (actor, action, target, data) VALUES (?1, ?2, ?3, ?4)",
            params![ch.actor, SWITCH_ACTION, ch.id, data],
        )?;
        Ok(())
    }
}

pub struct Auth {
    pub clock: ManualClock,
    pub sessions: Sessions,
    pub owner: Ulid,
    pub editor: Ulid,
}

/// Add the auth and audit tables plus an owner and an editor to the fixture database.
pub fn install(fx: &Fixture) -> Auth {
    let mut migs = rbac::migrations().unwrap();
    migs.extend(session::migrations().unwrap());
    migs.push(Migration::new("nocturne_audit", 1, AUDIT).unwrap());
    migrate::run(&fx.db, &migs).unwrap();
    let (owner, editor) = rbac::in_tx(&fx.store, |c| {
        let o = rbac::create_first_owner(c, &NoRbacAudit, "Nocturne Owner")?;
        let e = rbac::create_user(c, &NoRbacAudit, o, "Nocturne Editor", "editor")?;
        Ok((o, e))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let sessions = Sessions::new(Policy::default(), Arc::new(clock.clone()));
    Auth {
        clock,
        sessions,
        owner,
        editor,
    }
}

impl Auth {
    /// A resolved session for `user` on `store`, stepped up now when `step_up`.
    pub fn session(&self, store: &Store, user: Ulid, step_up: bool) -> Session {
        let who = SignIn {
            user,
            passkey: Ulid::new(),
        };
        let mut issued = self.sessions.sign_in(store, who, "test", None).unwrap();
        if step_up {
            issued = self.sessions.step_up(store, &issued.token, who).unwrap();
        }
        self.sessions.resolve(store, &issued.token).unwrap()
    }

    /// Re-resolve `user`'s fresh step-up session after `ms` have passed.
    pub fn stale(&self, store: &Store, user: Ulid, ms: i64) -> Session {
        let who = SignIn {
            user,
            passkey: Ulid::new(),
        };
        let issued = self.sessions.sign_in(store, who, "test", None).unwrap();
        let issued = self.sessions.step_up(store, &issued.token, who).unwrap();
        self.clock.advance(ms);
        self.sessions.resolve(store, &issued.token).unwrap()
    }
}

/// sha256 (hex) of the file at `p`.
pub fn sha(p: &Path) -> String {
    sha256_hex(&std::fs::read(p).unwrap())
}

/// The single integer `sql` returns.
pub fn count(store: &Store, sql: &str) -> i64 {
    store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}
