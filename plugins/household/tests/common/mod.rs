//! Test rig: a temp-file store migrated through lilith-store's runner, the plugin's
//! walled handle with a recording audit sink, a fake vault seal, a temp object store,
//! a hand-set clock, and a fake host. Fixtures are "Nocturne" runs.
#![allow(dead_code)]

pub mod files;
pub mod web;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_household::{Household, HouseholdPlugin, Sealer, ID};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};
use sha2::{Digest, Sha256};

/// 2026-12-08 12:00 UTC.
pub const NOW: i64 = 1_796_731_200_000;
pub const DAY: i64 = 86_400_000;
pub const NOTES: &str = "Nocturne-severe peanut allergy, epipen in the left pocket";

/// Stand-in for the vault seal: a keyed XOR stream plus a tag (never the plaintext).
pub struct FakeSeal;

fn stream(i: usize) -> u8 {
    (i as u8).wrapping_mul(31).wrapping_add(0x5a)
}

impl Sealer for FakeSeal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = b"SEALv1".to_vec();
        out.extend(plain.iter().enumerate().map(|(i, b)| b ^ stream(i)));
        Ok(out)
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let body = sealed.strip_prefix(b"SEALv1").ok_or("tampered")?;
        Ok(body
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ stream(i))
            .collect())
    }
    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String> {
        let mut h = Sha256::new();
        h.update(b"fake-key\0");
        h.update(domain.as_bytes());
        h.update([0]);
        h.update(data);
        Ok(h.finalize().into())
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub h: Household,
    pub clock: Arc<AtomicI64>,
    pub audit: Arc<Mutex<Vec<(String, String, String)>>>,
}

impl Rig {
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
    pub fn app(&self) -> axum::Router {
        let p = HouseholdPlugin::new(self.h.clone(), Arc::new(web::Fake));
        p.routes().unwrap()
    }
    /// Every byte of the database files (main + WAL), for plaintext scans.
    pub fn raw(&self) -> Vec<u8> {
        let mut all = Vec::new();
        for f in ["household.sqlite3", "household.sqlite3-wal"] {
            all.extend(std::fs::read(self.dir.path().join(f)).unwrap_or_default());
        }
        all
    }
    pub fn objects(&self) -> usize {
        walk(&self.dir.path().join("objects"))
    }
    /// (actor, subject, action, kind, reason) rows, oldest first.
    pub fn log(&self) -> Vec<(String, String, String, String, String)> {
        let mut v: Vec<_> = self
            .h
            .access_log("", 500)
            .unwrap()
            .into_iter()
            .map(|e| (e.actor, e.subject, e.action, e.kind, e.reason))
            .collect();
        v.reverse();
        v
    }
}

fn walk(p: &std::path::Path) -> usize {
    std::fs::read_dir(p).map_or(0, |d| {
        d.flatten()
            .map(|e| {
                if e.path().is_dir() {
                    walk(&e.path())
                } else {
                    1
                }
            })
            .sum()
    })
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("household.sqlite3");
    let ms: Vec<Migration> = HouseholdPlugin::default()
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
    let handle = PluginStore::new(store.clone(), "household_")
        .unwrap()
        .with_audit(sink);
    std::fs::create_dir_all(dir.path().join("objects")).unwrap();
    let objects = Arc::new(LocalStore::new(dir.path().join("objects")).unwrap());
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let h = Household::new(
        handle,
        Arc::new(FakeSeal),
        objects,
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        store,
        h,
        clock,
        audit,
    }
}
