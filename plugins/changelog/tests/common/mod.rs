//! Shared test rig: an in-memory store with the changelog migration applied through
//! the guarded store, a hand-advanced clock and the "Nocturne" fixture log.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_changelog::Changelog;
use lilith_store::{PluginStore, Store};

/// The fixture log (newest first, `git log` format from the crate docs).
pub const LOG: &str = include_str!("../fixtures/nocturne.gitlog.txt");
/// Short ids of the fixture's kept commits.
pub const SYNC: &str = "9f1e2d3c4b5a";
pub const UNDO: &str = "6c8b9a0f1827";

/// A hand-advanced clock (milliseconds).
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

/// The changelog's walled handle, built the host's way (prefix fixed here).
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "changelog_").unwrap()
}

/// A fresh changelog (unique in-memory db per `name`) and its clock.
pub fn changelog(name: &str) -> (Changelog, Manual) {
    let clock = Manual(Arc::new(AtomicI64::new(1_772_700_000_000)));
    let c = clock.clone();
    (
        Changelog::new(walled(&store(name)), Arc::new(move || c.now())),
        clock,
    )
}

/// A changelog already regenerated from the fixture log.
pub fn seeded(name: &str) -> Changelog {
    let (l, _) = changelog(name);
    l.regenerate(LOG).unwrap();
    l
}
