//! Shared test rig: an in-memory store with the roadmap migration applied through the
//! guarded store, a hand-advanced clock, and a fixed member set ("Nocturne" fixtures).
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_roadmap::{card, Board, Card};
use lilith_store::{PluginStore, Store};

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

/// Member accounts the fake live check accepts.
pub const MEMBERS: [&str; 2] = ["member-ada", "member-bo"];

pub fn store(name: &str) -> Store {
    let store = Store::memory(name).unwrap();
    let all = [
        include_str!("../../migrations/0001_init.sql"),
        include_str!("../../migrations/0002_origins.sql"),
    ]
    .join("\n");
    let body: String = all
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

/// The board's walled handle, built the host's way (prefix fixed here).
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "roadmap_").unwrap()
}

/// A fresh board (unique in-memory db per `name`) and its clock.
pub fn board(name: &str) -> (Board, Manual) {
    let clock = Manual(Arc::new(AtomicI64::new(1_700_000_000_000)));
    let c = clock.clone();
    let b = Board::new(
        walled(&store(name)),
        Arc::new(move || c.now()),
        Arc::new(|m: &str| MEMBERS.contains(&m)),
    );
    (b, clock)
}

/// Parse a card from text (file name `<id>.md`).
pub fn card(id: &str, text: &str) -> Card {
    card::parse(&format!("{id}.md"), text.as_bytes()).unwrap()
}

/// The Nocturne fixture: one public card, one private, one with no Visibility line.
pub fn nocturne() -> Vec<Card> {
    vec![
        card(
            "NOC-1",
            "# NOC-1 Nocturne offline sync\nStatus: now\nVisibility: public\nTags: sync",
        ),
        card(
            "NOC-2",
            "# NOC-2 Secret night mode\nStatus: next\nVisibility: private\nTags: sync",
        ),
        card(
            "NOC-3",
            "# NOC-3 Hidden lunar widget\nStatus: later\nTags: sync",
        ),
    ]
}
