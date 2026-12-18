//! Shared rig: an in-memory store with the releases migration applied, the walled
//! handle built the host's way, a hand-advanced clock, and "Nocturne" fixtures.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_releases::{Artifact, NewRelease, Shelf};
use lilith_store::{PluginStore, Store};

#[derive(Debug, Clone)]
pub struct Manual(pub Arc<AtomicI64>);

impl Manual {
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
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

pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "releases_").unwrap()
}

pub fn shelf(name: &str) -> (Shelf, Manual) {
    let clock = Manual(Arc::new(AtomicI64::new(1_700_000_000_000)));
    let c = clock.clone();
    (
        Shelf::new(walled(&store(name)), Arc::new(move || c.now())),
        clock,
    )
}

pub fn sha(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

pub fn art(os: &str, sum: &str) -> Artifact {
    Artifact {
        os: os.into(),
        arch: "x86_64".into(),
        file_name: format!("nocturne-{os}.bin"),
        size: 2_097_152,
        sha256: sum.into(),
    }
}

pub fn rel(version: &str, sums: &[(&str, &str)]) -> NewRelease {
    NewRelease {
        channel: "beta".into(),
        version: version.into(),
        notes: "Nocturne beta".into(),
        artifacts: sums.iter().map(|(os, s)| art(os, s)).collect(),
    }
}
