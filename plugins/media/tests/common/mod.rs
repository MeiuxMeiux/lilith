//! Shared rig: an in-memory store with the media migration applied through the guarded
//! store, a temp-dir object store, a fixed clock, and a fake host ("Nocturne" fixtures).
#![allow(dead_code)]

use std::sync::Arc;

use axum::http::HeaderMap;
use lilith_plugin_media::{Caller, Host, Library};
use lilith_storage::LocalStore;
use lilith_store::{PluginStore, Store};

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

/// A fresh library (unique in-memory db per `name`) over a temp object dir.
pub fn library(name: &str) -> (Library, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let objects = Arc::new(LocalStore::new(dir.path()).unwrap());
    let db = PluginStore::new(store(name), "media_").unwrap();
    (
        Library::new(db, objects, Arc::new(|| 1_700_000_000_000)),
        dir,
    )
}

/// Fake host: header `x-who` names the caller; `x-csrf: ok` passes CSRF; holders of
/// every perm are listed in `perms`.
pub struct Fake {
    pub perms: Vec<(&'static str, &'static str)>,
}

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-who")?.to_str().ok()?.to_owned();
        let csrf_ok = head.get("x-csrf").is_some_and(|v| v == "ok");
        Some(Caller { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        self.perms.iter().any(|(m, p)| *m == member && *p == perm)
    }
}

/// Nocturne staff: an admin (both perms) and an editor (upload only).
pub fn staff() -> Arc<dyn Host> {
    Arc::new(Fake {
        perms: vec![
            ("admin-nyx", "media.upload"),
            ("admin-nyx", "media.manage"),
            ("editor-luna", "media.upload"),
        ],
    })
}
