//! Shared test rig: an in-memory store (telemetry gets it walled to `telemetry_`) with the telemetry migration applied through
//! the guarded store, a hand-advanced clock and "Nocturne" install ids.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_telemetry::{Batch, Incoming, Schema, Telemetry};
use lilith_store::{PluginStore, Store};
use serde_json::{json, Value};

/// Two Nocturne installs.
pub const NOCTURNE_A: &str = "nocturne-install-aaaa-0001";
pub const NOCTURNE_B: &str = "nocturne-install-bbbb-0002";
pub const DAY_MS: i64 = 86_400_000;

/// A hand-advanced clock (milliseconds).
#[derive(Debug, Clone)]
pub struct Manual(pub Arc<AtomicI64>);

impl Manual {
    pub fn days(&self, n: i64) {
        self.0.fetch_add(n * DAY_MS, Ordering::SeqCst);
    }
    pub fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub fn store(name: &str) -> Store {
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
    store
}

/// The host-built handle: `s` walled to `telemetry_`.
pub fn walled(s: &Store) -> PluginStore {
    PluginStore::new(s.clone(), "telemetry_").unwrap()
}

/// Fresh telemetry (unique in-memory db per `name`), its store and clock.
pub fn telemetry(name: &str) -> (Telemetry, Store, Manual) {
    let clock = Manual(Arc::new(AtomicI64::new(1_772_700_000_000)));
    let c = clock.clone();
    let s = store(name);
    let t = Telemetry::new(walled(&s), Schema::builtin(), Arc::new(move || c.now()));
    (t, s, clock)
}

pub fn ev(name: &str, props: Value) -> Incoming {
    serde_json::from_value(json!({ "name": name, "props": props })).unwrap()
}

pub fn batch(install: &str, events: Vec<Incoming>) -> Batch {
    Batch {
        install_id: install.into(),
        events,
    }
}

/// Every aggregate row: (install_hash, name, props_json, count).
pub fn rows(s: &Store) -> Vec<(String, String, String, i64)> {
    s.read(|c| {
        c.all(
            "SELECT install_hash, name, props_json, count FROM telemetry_daily \
             ORDER BY install_hash, name, props_json",
            [],
        )
    })
    .unwrap()
}
