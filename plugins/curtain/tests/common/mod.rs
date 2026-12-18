//! Shared test rig: an in-memory store with the curtain migration applied, a
//! hand-advanced clock and an audit sink that records events ("Nocturne" fixtures).
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_curtain::Curtain;
use lilith_store::{AuditEvent, AuditSink, PluginStore, Store};

pub const HOUR: i64 = 3_600_000;

pub struct Rig {
    pub store: Store,
    pub svc: Curtain,
    pub clock: Arc<AtomicI64>,
    pub events: Arc<Mutex<Vec<AuditEvent>>>,
}

impl Rig {
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn actions(&self) -> Vec<String> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .map(|e| e.action.clone())
            .collect()
    }
}

pub fn rig(name: &str) -> Rig {
    let store = Store::memory(name).unwrap();
    let body: String = include_str!("../../migrations/0001_init.sql")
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
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = events.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        seen.lock().unwrap().push(e.clone());
        Ok(())
    });
    let clock = Arc::new(AtomicI64::new(1_800_000_000_000));
    let t = clock.clone();
    let handle = PluginStore::new(store.clone(), "curtain_")
        .unwrap()
        .with_audit(sink);
    let svc = Curtain::new(handle, Arc::new(move || t.load(Ordering::SeqCst)));
    Rig {
        store,
        svc,
        clock,
        events,
    }
}
