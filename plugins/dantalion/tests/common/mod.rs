//! Test rig: a temp-file store migrated through lilith-store's runner (the host's path),
//! walled to `dantalion_` like the host does, a hand clock whose sleep advances it, and
//! an in-memory source over "Nocturne" community items.
#![allow(dead_code)]

mod mem;
pub mod seed;
#[allow(unused_imports)]
pub use mem::Mem;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_dantalion::{
    Archive, DantalionPlugin, Kind, Pace, RawItem, Source, Watches, Worker, PLUGIN,
};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{PluginStore, Store};

/// 2026-11-21T10:00:00Z in ms; item times are unix seconds before it.
pub const NOW: i64 = 1_795_255_200_000;
pub const T0: i64 = 1_790_000_000;

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub archive: Archive,
    pub clock: Arc<AtomicI64>,
    pub slept: Arc<Mutex<Vec<i64>>>,
}

impl Rig {
    pub fn now(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn watches(&self) -> Watches {
        Watches(self.archive.clone())
    }
    /// A worker whose sleep advances the hand clock and records the wait.
    pub fn worker(&self, pace: Pace, src: Arc<dyn Source>) -> Worker {
        let (c, s) = (self.clock.clone(), self.slept.clone());
        let sleep = Arc::new(move |ms: i64| {
            s.lock().unwrap().push(ms);
            c.fetch_add(ms, Ordering::SeqCst);
        });
        Worker::new(self.archive.clone(), pace, sleep).with_source(src)
    }
}

pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "dantalion_").unwrap()
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("dantalion.sqlite3");
    let ms: Vec<Migration> = DantalionPlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let archive = Archive::new(walled(&store), Arc::new(move || c.load(Ordering::SeqCst)));
    let slept = Arc::new(Mutex::new(Vec::new()));
    Rig {
        dir,
        store,
        archive,
        clock,
        slept,
    }
}

/// Small pages so every test crosses several.
pub fn pace() -> Pace {
    Pace {
        gap_ms: 1_000,
        limit: 4,
        refresh_ms: 3_600_000,
        backoff_ms: 60_000,
    }
}

pub fn post(n: i64, community: &str) -> RawItem {
    RawItem {
        id: format!("p{n}"),
        kind: Kind::Post,
        community: community.into(),
        thread: None,
        parent: None,
        author: Some(format!("NocturneUser{}", n % 3)),
        title: format!("Nocturne lantern {n}"),
        body: format!("post number {n} about the Nocturne lantern"),
        score: n,
        created: T0 + n * 60,
    }
}

pub fn comment(n: i64, community: &str) -> RawItem {
    RawItem {
        id: format!("c{n}"),
        kind: Kind::Comment,
        thread: Some(format!("p{}", n / 2)),
        title: String::new(),
        body: format!("reply {n} on the moth trail"),
        ..post(n, community)
    }
}

/// 10 posts and 6 comments in `community`.
pub fn corpus(community: &str) -> Vec<RawItem> {
    let mut v: Vec<RawItem> = (1..=10).map(|n| post(n, community)).collect();
    v.extend((1..=6).map(|n| comment(n, community)));
    v
}
