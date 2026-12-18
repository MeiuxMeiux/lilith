//! Test rig: temp-dir db (auth + notes), owner/admin/editor, clock, minting, audit sink.
#![allow(dead_code)]

pub mod host;
pub mod host_fx;
pub mod http;
pub mod notes;

use std::sync::{Arc, Mutex};

use lilith_auth::agent::{self, Agents, Minted, Scope};
use lilith_auth::session::{Policy, Sessions};
use lilith_auth::webauthn::{ManualClock, SignIn};
use lilith_auth::{rbac, session, webauthn};
use lilith_mcp::{Audit, Entry, Registry, Server};
use lilith_store::{migrate, Conn, Store, Ulid};
use serde_json::Value;
use zeroize::Zeroizing;

pub const T0: i64 = 1_790_000_000_000;
pub const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug)]
pub struct Quiet;

impl rbac::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

impl agent::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &agent::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Shared audit recorder (the server owns a clone).
#[derive(Debug, Clone, Default)]
pub struct Rec(pub Arc<Mutex<Vec<Entry>>>);

impl Audit for Rec {
    fn record(&self, e: &Entry) -> Result<(), String> {
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

#[derive(Debug)]
pub struct Rig {
    pub dir: tempfile::TempDir,
    pub path: std::path::PathBuf,
    pub store: Store,
    pub clock: ManualClock,
    pub agents: Agents,
    pub audit: Rec,
    pub owner: Ulid,
    pub admin: Ulid,
    pub editor: Ulid,
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(webauthn::migrations().unwrap());
    migs.extend(session::migrations().unwrap());
    migs.extend(agent::migrations().unwrap());
    migs.push(migrate::Migration::new(notes::ID, 1, notes::V1).unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let (owner, admin, editor) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &Quiet, "Nocturne Owner")?;
        let a = rbac::create_user(c, &Quiet, o, "Nocturne Admin", "admin")?;
        let e = rbac::create_user(c, &Quiet, o, "Nocturne Editor", "editor")?;
        Ok((o, a, e))
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let agents = Agents::new(Arc::new(clock.clone()));
    #[rustfmt::skip]
    return Rig { dir, path, store, clock, agents, audit: Rec::default(), owner, admin, editor };
}

impl Rig {
    /// `by` signs in, steps up, and mints `scopes` for a day.
    pub fn mint_by(&self, by: Ulid, scopes: &[Scope]) -> Minted {
        let s = Sessions::new(Policy::default(), Arc::new(self.clock.clone()));
        let who = || SignIn {
            user: by,
            passkey: Ulid::new(),
        };
        let issued = s
            .sign_in(&self.store, who(), "Nocturne test", None)
            .unwrap();
        let up = s.step_up(&self.store, &issued.token, who()).unwrap();
        let session = s.resolve(&self.store, &up.token).unwrap();
        self.agents
            .mint(&self.store, &Quiet, &session, "Nocturne bot", scopes, DAY)
            .unwrap()
    }

    pub fn mint(&self, scopes: &[Scope]) -> Minted {
        self.mint_by(self.admin, scopes)
    }

    pub fn revoke(&self, id: Ulid) {
        self.agents
            .revoke(&self.store, &Quiet, self.admin, id)
            .unwrap();
    }

    /// The owner moves `user` to `role` (live; agent tokens re-check the minter).
    pub fn set_role(&self, user: Ulid, role: &str) {
        rbac::in_tx(&self.store, |c| {
            rbac::set_role(c, &Quiet, self.owner, user, role)
        })
        .unwrap();
    }

    pub fn server_with(&self, reg: Registry, token: &str) -> Server {
        let tok = Zeroizing::new(token.to_string());
        let (ag, audit) = (self.agents.clone(), Box::new(self.audit.clone()));
        Server::new(reg, self.store.clone(), ag, Box::new(Quiet), audit, tok)
    }

    pub fn server(&self, token: &str) -> Server {
        self.server_with(notes::full(), token)
    }

    pub fn entries(&self) -> Vec<Entry> {
        self.audit.0.lock().unwrap().clone()
    }
}

/// Send one request line, parse the reply.
pub fn ask(s: &Server, method: &str, params: Value) -> Value {
    let line = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    serde_json::from_str(&s.handle(&line.to_string()).expect("reply")).unwrap()
}

/// Names from a `tools/list` reply.
pub fn names(reply: &Value) -> Vec<String> {
    reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}
