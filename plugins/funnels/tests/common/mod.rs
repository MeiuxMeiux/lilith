//! Shared rig: a temp-dir database with the funnels migration, a fake vault seal
//! (XOR stream + SHA-256 MAC, test only), a hand-set clock and a recording audit sink.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_funnels::{Book, Funnels, Sealer, StepKind, VariantState, ID};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};
use sha2::{Digest, Sha256};

pub const NOON: i64 = 1_773_489_600_000;
pub const CONSENT: &str = "Send me Nocturne launch news. I can leave any time.";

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
    pub book: Book,
    pub clock: Arc<AtomicI64>,
    pub audit: Arc<Mutex<Vec<String>>>,
}

impl Rig {
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
    /// Every byte of the database files (main + WAL), for plaintext scans.
    pub fn raw(&self) -> Vec<u8> {
        let mut all = Vec::new();
        for f in ["funnels.sqlite3", "funnels.sqlite3-wal"] {
            all.extend(std::fs::read(self.dir.path().join(f)).unwrap_or_default());
        }
        all
    }
    /// A funnel "launch" with landing and capture steps; returns (funnel, capture step).
    pub fn launch(&self) -> (String, String) {
        let f = self
            .book
            .create_funnel("nocturne-admin", "launch", "Nocturne launch")
            .unwrap();
        self.book
            .add_step("nocturne-admin", &f, StepKind::Landing)
            .unwrap();
        let s = self
            .book
            .add_step("nocturne-admin", &f, StepKind::Capture)
            .unwrap();
        (f, s)
    }
    /// A live variant on `step` with `weight`.
    pub fn live(&self, step: &str, label: &str, weight: i64) -> String {
        let v = self
            .book
            .add_variant("nocturne-admin", step, label, weight)
            .unwrap();
        self.book
            .set_state("nocturne-admin", &v, VariantState::Live)
            .unwrap();
        v
    }
}

/// The walled handle the plugin gets, with the recording audit sink.
pub fn walled(store: &Store, audit: &Arc<Mutex<Vec<String>>>) -> PluginStore {
    let log = audit.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        let line = format!("{} {} {} {}", e.actor, e.action, e.target, e.data);
        log.lock().unwrap().push(line);
        Ok(())
    });
    PluginStore::new(store.clone(), "funnels_")
        .unwrap()
        .with_audit(sink)
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("funnels.sqlite3");
    let ms: Vec<Migration> = Funnels
        .migrations()
        .iter()
        .map(|m| Migration::new(ID, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(AtomicI64::new(NOON));
    let c = clock.clone();
    let now = Arc::new(move || c.load(Ordering::SeqCst));
    let book = Book::new(walled(&store, &audit), Arc::new(FakeSeal), now);
    Rig {
        dir,
        store,
        book,
        clock,
        audit,
    }
}
