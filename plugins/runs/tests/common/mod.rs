//! Test rig: a temp-file store migrated through lilith-store's runner, the walled handle
//! with a recording audit sink, switchable requirement providers, a crew cap and a
//! hand-set clock. Fixtures are "Nocturne" runs.
#![allow(dead_code)]

pub mod web;

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_runs::sched::Template;
use lilith_plugin_runs::{Crew, Requirement, Runs, RunsPlugin, ID};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};

/// 2026-12-08 12:00 UTC (a Tuesday).
pub const NOW: i64 = 1_796_731_200_000;
pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 86_400_000;

/// Says yes for dependents in its set; records the run start it was asked about.
pub struct Req {
    pub name: &'static str,
    pub yes: Mutex<HashSet<String>>,
    pub asked: Mutex<Vec<i64>>,
}

impl Requirement for Req {
    fn name(&self) -> &str {
        self.name
    }
    fn ok(&self, dep: &str, at_ms: i64) -> bool {
        self.asked.lock().unwrap().push(at_ms);
        self.yes.lock().unwrap().contains(dep)
    }
}

/// -1 = no crew limit.
pub struct Cap(pub AtomicI64);

impl Crew for Cap {
    fn cap(&self, _run: &str) -> Option<i64> {
        let n = self.0.load(Ordering::SeqCst);
        (n >= 0).then_some(n)
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub r: Runs,
    pub clock: Arc<AtomicI64>,
    pub crew: Arc<Cap>,
    pub waiver: Arc<Req>,
    pub member: Arc<Req>,
    pub audit: Arc<Mutex<Vec<(String, String, String)>>>,
}

impl Rig {
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
    pub fn app(&self) -> axum::Router {
        RunsPlugin::new(self.r.clone(), Arc::new(web::Fake))
            .routes()
            .unwrap()
    }
    /// Both requirements say yes for `dep`.
    pub fn pass(&self, dep: &str) {
        self.waiver.yes.lock().unwrap().insert(dep.into());
        self.member.yes.lock().unwrap().insert(dep.into());
    }
    /// Booking on and one open Nocturne run (Sunday 2026-12-13 11:00 New York, 4 h).
    pub fn open_run(&self) -> String {
        self.r.set_booking(true).unwrap();
        let id = self.r.add_template(&sunday(240)).unwrap();
        let runs = self.r.generate(&id).unwrap();
        let e = serde_json::from_str(r#"{"open": true}"#).unwrap();
        self.r.edit_run(&runs[0], &e).unwrap();
        runs[0].clone()
    }
}

/// Nocturne Sunday template, 2026-12-13 only, 11:00 New York, active.
pub fn sunday(block: u32) -> Template {
    Template {
        name: "Nocturne Sunday".into(),
        weekdays: vec![0],
        start_min: 11 * 60,
        block_min: Some(block),
        from_day: "2026-12-13".into(),
        to_day: "2026-12-13".into(),
        skip: vec![],
        tz: "America/New_York".into(),
        active: true,
    }
}

fn req(name: &'static str) -> Arc<Req> {
    Arc::new(Req {
        name,
        yes: Mutex::default(),
        asked: Mutex::default(),
    })
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("runs.sqlite3");
    let ms: Vec<Migration> = RunsPlugin::default()
        .migrations()
        .iter()
        .map(|m| Migration::new(ID, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let a = audit.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        let v: serde_json::Value = serde_json::from_str(&e.data).expect("audit data is JSON");
        assert!(v.is_object(), "audit data is a JSON object");
        a.lock()
            .unwrap()
            .push((e.actor.clone(), e.action.clone(), e.data.clone()));
        Ok(())
    });
    let handle = PluginStore::new(store, "runs_").unwrap().with_audit(sink);
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let crew = Arc::new(Cap(AtomicI64::new(-1)));
    let (waiver, member) = (req("waiver"), req("membership"));
    let gates: Vec<Arc<dyn Requirement>> = vec![waiver.clone(), member.clone()];
    let r = Runs::new(
        handle,
        gates,
        crew.clone(),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        r,
        clock,
        crew,
        waiver,
        member,
        audit,
    }
}
