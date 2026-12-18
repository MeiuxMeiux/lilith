//! Shared rig: an in-memory store with the visits migration applied, a hand-set clock,
//! a fake host (sessions by cookie name) and an audit sink that records ("Nocturne").
#![allow(dead_code)]

pub mod api;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use axum::http::{header, HeaderMap};
use lilith_plugin_visits::{Host, Tally, Watch};
use lilith_store::{AuditSink, PluginStore, Store};

/// 2026-03-14 12:00 UTC (ms).
pub const NOON: i64 = 1_773_489_600_000;
pub const DAY: i64 = 86_400_000;

pub struct Rig {
    pub store: Store,
    pub tally: Tally,
    pub clock: Arc<AtomicI64>,
    pub audit: Arc<Mutex<Vec<String>>>,
}

impl Rig {
    pub fn set(&self, ms: i64) {
        self.clock.store(ms, Ordering::SeqCst);
    }
}

pub fn rig(name: &str) -> Rig {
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
    let audit = Arc::new(Mutex::new(Vec::new()));
    let log = audit.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        log.lock()
            .unwrap()
            .push(format!("{} {} {}", e.actor, e.action, e.target));
        Ok(())
    });
    let walled = PluginStore::new(store.clone(), "visits_")
        .unwrap()
        .with_audit(sink);
    let clock = Arc::new(AtomicI64::new(NOON));
    let c = clock.clone();
    let tally = Tally::new(walled, Arc::new(move || c.load(Ordering::SeqCst)));
    Rig {
        store,
        tally,
        clock,
        audit,
    }
}

fn cookie(h: &HeaderMap) -> &str {
    h.get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// Cookie `s=<who>` signs in; `<who>` = owner | admin | editor; `up` marks step-up.
pub struct Fake;

impl Host for Fake {
    fn who(&self, h: &HeaderMap) -> Option<String> {
        let c = cookie(h);
        c.strip_prefix("s=")
            .map(|w| w.split(';').next().unwrap_or("").to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        member == "owner" || (member == "admin" && perm == "visits.view")
    }
    fn stepped_up(&self, h: &HeaderMap) -> bool {
        cookie(h).contains(";up")
    }
}

/// Skips any session cookie or a `curtain_preview` cookie; `on` = plugin enabled.
pub struct Eyes(pub bool);

impl Watch for Eyes {
    fn on(&self) -> bool {
        self.0
    }
    fn skip(&self, h: &HeaderMap) -> bool {
        let c = cookie(h);
        c.starts_with("s=") || c.contains("curtain_preview")
    }
}

/// A browser-like head: UA, Accept-Language, and extra pairs.
pub fn browser(extra: &[(&'static str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(
        header::USER_AGENT,
        "Mozilla/5.0 (X11; Linux) Nocturne/1.0".parse().unwrap(),
    );
    h.insert(header::ACCEPT_LANGUAGE, "en-GB,en;q=0.8".parse().unwrap());
    h.insert(header::HOST, "nocturne.example".parse().unwrap());
    for (k, v) in extra {
        h.insert(*k, v.parse().unwrap());
    }
    h
}
