//! Test rig: a temp-file store migrated through lilith-store's runner, a fake runs source
//! ("Nocturne" runs) and a hand-set clock.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_crew::{CrewPlugin, Roster, RunRef, Runs, ID};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{PluginStore, Store};

/// 2026-12-08 12:00 UTC.
pub const NOW: i64 = 1_796_731_200_000;

#[derive(Default)]
pub struct Fake(pub Mutex<BTreeMap<String, RunRef>>);

impl Runs for Fake {
    fn run(&self, id: &str) -> Option<RunRef> {
        self.0.lock().unwrap().get(id).cloned()
    }
    fn upcoming(&self, day: &str) -> Vec<RunRef> {
        let mut v: Vec<RunRef> = self
            .0
            .lock()
            .unwrap()
            .values()
            .filter(|r| r.day.as_str() >= day)
            .cloned()
            .collect();
        v.sort_by(|a, b| a.day.cmp(&b.day));
        v
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub r: Roster,
    pub runs: Arc<Fake>,
    pub clock: Arc<AtomicI64>,
}

impl Rig {
    /// An open Nocturne run on `day` with `seats` and `booked`.
    pub fn run(&self, id: &str, day: &str, seats: Option<i64>, booked: i64) {
        let r = RunRef {
            id: id.into(),
            title: format!("Nocturne {id}"),
            day: day.into(),
            open: true,
            seats,
            booked,
        };
        self.runs.0.lock().unwrap().insert(id.into(), r);
    }
    /// An adult with a background check ending on `expires`.
    pub fn adult(&self, name: &str, expires: &str) -> String {
        let m = self.r.add_member(name, "adult", "", None).unwrap();
        self.r.add_cert(&m.id, "background", expires).unwrap();
        m.id
    }
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("crew.sqlite3");
    let ms: Vec<Migration> = CrewPlugin::default()
        .migrations()
        .iter()
        .map(|m| Migration::new(ID, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let runs = Arc::new(Fake::default());
    let r = Roster::new(
        PluginStore::new(store, "crew_").unwrap(),
        runs.clone(),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        r,
        runs,
        clock,
    }
}

impl Rig {
    /// Two text columns of `sql` read straight from the store file (logs have no API).
    pub fn r_log(&self, sql: &str) -> Vec<(String, String)> {
        let c = rusqlite::Connection::open(self.dir.path().join("crew.sqlite3")).unwrap();
        let mut st = c.prepare(sql).unwrap();
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        rows.map(Result::unwrap).collect()
    }
}
