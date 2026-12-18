//! Test rig: a temp-file store migrated through lilith-store's runner, the plugin's
//! walled handle with a recording audit sink, a temp object store, a hand-set clock.
//! Fixtures are "Nocturne" runs.
#![allow(dead_code)]

pub mod web;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_waivers::{Expiry, SignIn, Signed, Waivers, WaiversPlugin, ID};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};

/// 2026-12-08 12:00 UTC.
pub const NOW: i64 = 1_796_731_200_000;
pub const DAY: i64 = 86_400_000;
pub const PATH: &str = "M 10 120 L 60 40 L 120 110 L 200 30";
pub const BODY: &str =
    "# Nocturne night run release\n\nI understand a Nocturne run is outdoors after dark.";

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub w: Waivers,
    pub objects: Arc<LocalStore>,
    pub clock: Arc<AtomicI64>,
    pub audit: Arc<Mutex<Vec<(String, String, String)>>>,
}

impl Rig {
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
    pub fn db(&self) -> std::path::PathBuf {
        self.dir.path().join("waivers.sqlite3")
    }
    /// The "night-run" document with one version valid `days` days.
    pub fn doc(&self, latest: bool, days: i64) {
        self.w
            .create_doc("admin-1", "night-run", "Nocturne night run", latest)
            .unwrap();
        self.w
            .publish("admin-1", "night-run", BODY, Expiry::Days(days))
            .unwrap();
    }
    pub fn sign(&self, n: i64, dependent: &str) -> Signed {
        self.w.sign(&sign_in(n, dependent)).unwrap()
    }
    pub fn actions(&self) -> Vec<String> {
        self.audit
            .lock()
            .unwrap()
            .iter()
            .map(|a| a.1.clone())
            .collect()
    }
}

pub fn sign_in(n: i64, dependent: &str) -> SignIn<'_> {
    SignIn {
        slug: "night-run",
        n,
        signer: "guardian-1",
        dependent,
        typed_name: "Ada Nocturne",
        sig_path: PATH,
        initials: &[],
        ip: "203.0.113.7",
        ua: "NocturneBrowser/1.0",
    }
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("waivers.sqlite3");
    let ms: Vec<Migration> = WaiversPlugin::default()
        .migrations()
        .iter()
        .map(|m| Migration::new(ID, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let a = audit.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        a.lock()
            .unwrap()
            .push((e.actor.clone(), e.action.clone(), e.target.clone()));
        Ok(())
    });
    let handle = PluginStore::new(store.clone(), "waivers_")
        .unwrap()
        .with_audit(sink);
    std::fs::create_dir_all(dir.path().join("objects")).unwrap();
    let objects = Arc::new(LocalStore::new(dir.path().join("objects")).unwrap());
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let w = Waivers::new(
        handle,
        objects.clone(),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        store,
        w,
        objects,
        clock,
        audit,
    }
}
