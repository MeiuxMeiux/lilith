//! Shared test rig: an in-memory store with the tickets migration applied through
//! the guarded store, a fixed clock, and "Nocturne" fixtures.
#![allow(dead_code)]

use std::sync::Arc;

use lilith_plugin_tickets::{Book, Kind, NewTicket, Reporter, Tickets};
use lilith_sdk::Plugin;
use std::sync::Mutex;

use lilith_store::{AuditEvent, AuditSink, PluginStore, Store};

pub const ORIGIN: &str = "https://nocturne.example";

/// A fresh in-memory store with every tickets migration applied in order.
pub fn store(name: &str) -> Store {
    let store = Store::memory(name).unwrap();
    for m in Tickets::default().migrations() {
        let body: String = m
            .sql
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
    }
    store
}

/// The book's walled handle, built the host's way (prefix fixed here).
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "tickets_").unwrap()
}

/// A host sink that records every staged event (the chain stays the host's).
pub fn recorder() -> (AuditSink, Arc<Mutex<Vec<AuditEvent>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let rec = seen.clone();
    let sink: AuditSink = Arc::new(move |_c, e| {
        rec.lock().unwrap().push(e.clone());
        Ok(())
    });
    (sink, seen)
}

/// A book over `store`, walled, with `sink` installed when given.
pub fn book_on(store: &Store, sink: Option<AuditSink>) -> Book {
    let h = match sink {
        Some(s) => walled(store).with_audit(s),
        None => walled(store),
    };
    Book::new(h, Arc::new(|| 1_700_000_000_000), ORIGIN).unwrap()
}

/// A fresh book (unique in-memory db per `name`).
pub fn book(name: &str) -> Book {
    book_on(&store(name), None)
}

pub fn ada() -> Reporter {
    Reporter::User("member-ada".into())
}

/// A valid Nocturne bug report.
pub fn new_ticket() -> NewTicket {
    NewTicket {
        title: "Nocturne player skips on resume".into(),
        body: "Steps:\n1. Pause\n2. Resume\nIt jumps ahead.".into(),
        kind: Kind::Bug,
        reporter: ada(),
        page_url: Some(format!("{ORIGIN}/listen?track=7")),
        user_agent: "Mozilla/5.0 (Nocturne test)".into(),
    }
}
