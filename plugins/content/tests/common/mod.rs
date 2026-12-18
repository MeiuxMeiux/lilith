//! Shared test setup: an in-memory store with the plugin's migration applied
//! statement by statement through the guarded store, and a manual clock.
#![allow(dead_code)]

pub mod disc;
pub mod html;
pub mod port;
pub mod snap;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_content::Tree;
use lilith_store::Store;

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

/// A store with `content_` tables (in memory).
pub fn store() -> Store {
    let store = Store::memory("nocturne-content").unwrap();
    let sql = [
        include_str!("../../migrations/0001_init.sql"),
        include_str!("../../migrations/0002_revisions.sql"),
        include_str!("../../migrations/0003_discover.sql"),
    ]
    .join("\n");
    let body: String = sql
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

/// A tree over a fresh in-memory store, clock at `start` ms.
pub fn tree_at(start: i64) -> (Tree, Manual) {
    let clock = Manual(Arc::new(AtomicI64::new(start)));
    let c = clock.clone();
    (Tree::new(store(), Arc::new(move || c.now())), clock)
}
