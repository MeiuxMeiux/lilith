//! Test rig: a temp-file store migrated through lilith-store's runner (the same path a
//! host takes), a hand-advanced clock and "Nocturne" holders.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lilith_plugin_credits::{Config, Credits, CreditsPlugin, Holder, Spend, DAY_MS, PLUGIN};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};

/// 2026-11-21T00:00:00Z plus ten hours.
pub const NOW: u64 = 1_795_219_200_000 + 10 * 3_600_000;

/// A hand-advanced clock; clones share the time.
#[derive(Debug, Clone)]
pub struct Manual(pub Arc<AtomicU64>);

impl Manual {
    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub credits: Credits,
    pub clock: Manual,
}

/// No daily grant, roomy caps: tests add exactly the units they reason about.
pub fn quiet() -> Config {
    Config {
        daily_member: 0,
        daily_guest: 0,
        member_day_cap: 1_000,
        guest_day_cap: 100,
        global_day_cap: 10_000,
        hold_ttl_ms: 60_000,
    }
}

/// The service's walled handle, built the host's way (prefix fixed here).
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "credits_").unwrap()
}

pub fn rig(cfg: Config) -> Rig {
    rig_with(cfg, None)
}

/// [`rig`] with a host audit sink installed on the service's store handle.
pub fn rig_with(cfg: Config, audit: Option<AuditSink>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("credits.sqlite3");
    let ms: Vec<Migration> = CreditsPlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Manual(Arc::new(AtomicU64::new(NOW)));
    let c = clock.clone();
    let handle = match audit {
        Some(sink) => walled(&store).with_audit(sink),
        None => walled(&store),
    };
    let credits = Credits::with_clock(handle, cfg, Arc::new(move || c.now()));
    Rig {
        dir,
        store,
        credits,
        clock,
    }
}

pub fn ada() -> Holder {
    Holder::member("nocturne-ada").unwrap()
}

pub fn bo() -> Holder {
    Holder::member("nocturne-bo").unwrap()
}

pub fn spend<'a>(h: &'a Holder, units: u64) -> Spend<'a> {
    Spend {
        holder: h,
        feature: "nocturne.render",
        units,
        needs_entitlement: false,
    }
}

/// Milliseconds to the next UTC midnight from `ms`.
pub fn to_midnight(ms: u64) -> u64 {
    DAY_MS - ms % DAY_MS
}
