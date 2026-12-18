//! Shared rig: an in-memory store with content + desk migrations, a hand-advanced
//! clock, fake live RBAC (a role per member, changeable mid-test), a recording audit
//! port and Nocturne fixtures. Content writes go through content's real Tree/Revisions.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_content::{Content, Revisions, Tree};
use lilith_plugin_desk::{Desk, DeskPlugin, Ports};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store};
use serde_json::{json, Value};

pub const OWNER: &str = "01OWNER0000000000000000000";
pub const ED: &str = "01EDITOR000000000000000000";
pub const ED2: &str = "01EDITOR200000000000000000";
pub const WRITER: &str = "01WRITER000000000000000000";
pub const BOT: &str = "01AGENT0000000000000000000";
pub const T0: i64 = 1_700_000_000_000;

/// Desk perms by role (mirrors plugin.toml defaults, plus a writer and an agent).
fn holds(role: &str, perm: &str) -> bool {
    match role {
        "owner" => true,
        "editor" => perm != "desk.publish",
        "writer" => matches!(perm, "desk.view" | "desk.pitch" | "desk.write"),
        "agent" => perm == "desk.write",
        _ => false,
    }
}

pub struct Rig {
    pub store: Store,
    pub desk: Desk,
    pub tree: Tree,
    pub clock: Arc<AtomicI64>,
    pub roles: Arc<Mutex<HashMap<String, String>>>,
    pub audit: Arc<Mutex<Vec<String>>>,
    pub audit_fails: Arc<AtomicBool>,
}

impl Rig {
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn set_role(&self, who: &str, role: &str) {
        self.roles.lock().unwrap().insert(who.into(), role.into());
    }
    pub fn audited(&self) -> Vec<String> {
        self.audit.lock().unwrap().clone()
    }
    pub fn plugin(&self, gate: Arc<dyn lilith_plugin_desk::Gate>) -> DeskPlugin {
        DeskPlugin::new(self.desk.clone(), gate)
    }
    pub fn count(&self, table: &str) -> i64 {
        let q = format!("SELECT COUNT(*) FROM {table}");
        self.store.read(|c| c.one::<(i64,)>(&q, [])).unwrap().0
    }
}

fn apply(store: &Store, sqls: &[&str]) {
    let body: String = sqls
        .concat()
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    store
        .write(|c| {
            for stmt in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                c.execute(stmt, [])?;
            }
            Ok(())
        })
        .unwrap();
}

/// A fresh rig over a unique in-memory db `name`.
pub fn rig(name: &str) -> Rig {
    let store = Store::memory(name).unwrap();
    let mut sqls: Vec<&str> = Content::default()
        .migrations()
        .iter()
        .map(|m| m.sql)
        .collect();
    sqls.extend(DeskPlugin::default().migrations().iter().map(|m| m.sql));
    apply(&store, &sqls);
    let clock = Arc::new(AtomicI64::new(T0));
    let roles: HashMap<String, String> = [(OWNER, "owner"), (ED, "editor"), (ED2, "editor")]
        .into_iter()
        .chain([(WRITER, "writer"), (BOT, "agent")])
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let roles = Arc::new(Mutex::new(roles));
    let (audit, audit_fails) = (
        Arc::new(Mutex::new(Vec::new())),
        Arc::new(AtomicBool::new(false)),
    );
    let ck = clock.clone();
    let cclock: lilith_plugin_content::Clock = Arc::new(move || ck.load(Ordering::SeqCst));
    let (r, a, f) = (roles.clone(), audit.clone(), audit_fails.clone());
    let ports = Ports {
        clock: cclock.clone(),
        can: Arc::new(move |who: &str, perm: &str| {
            r.lock()
                .unwrap()
                .get(who)
                .is_some_and(|role| holds(role, perm))
        }),
    };
    let sink: AuditSink = Arc::new(move |_c, ev| {
        if f.load(Ordering::SeqCst) {
            return Err(lilith_store::Error::Refused("audit chain refused".into()));
        }
        let line = format!("{} {} {}", ev.actor, ev.action, ev.target);
        a.lock().unwrap().push(line);
        Ok(())
    });
    let walled = PluginStore::new(store.clone(), "desk_").unwrap();
    let tree = Tree::new(store.clone(), cclock.clone());
    let revs = Revisions::new(store.clone(), cclock);
    let desk = Desk::new(walled.with_audit(sink), ports, tree.clone(), revs);
    Rig {
        store,
        desk,
        tree,
        clock,
        roles,
        audit,
        audit_fails,
    }
}

/// `n` words of plain Nocturne copy as one rich-text block per 50 words.
pub fn words(n: usize) -> Vec<Value> {
    let w: Vec<&str> = "Nocturne keeps the night calm and the lights low for readers"
        .split(' ')
        .collect();
    let all: Vec<&str> = (0..n).map(|i| w[i % w.len()]).collect();
    all.chunks(50)
        .map(|c| json!({ "kind": "rich_text", "spans": [{ "text": c.join(" ") }] }))
        .collect()
}

/// A body that passes every check: 320 words.
pub fn good_body() -> Value {
    Value::Array(words(320))
}
