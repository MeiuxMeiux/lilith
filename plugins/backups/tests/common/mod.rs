//! Shared fixtures: a temp-dir live database (WAL), a local backups bucket, a temp age
//! identity generated in-test (never stored), and an alert collector.
#![allow(dead_code)]

pub mod owner;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lilith_plugin_backups::{
    Alert, AlertSink, Config, Drill, Runner, MIGRATION_V1, MIGRATION_V2, MIGRATION_V3,
};
use lilith_storage::{LocalStore, ObjectStore};
use lilith_store::migrate::{self, Migration};
use lilith_store::{params, Store};

const DEMO: &str = "CREATE TABLE IF NOT EXISTS demo_rows (
    id INTEGER PRIMARY KEY, body TEXT NOT NULL);";

pub struct Fixture {
    pub db: PathBuf,
    pub store: Store,
    pub identity: age::x25519::Identity,
    pub alerts: Arc<Mutex<Vec<Alert>>>,
}

impl Fixture {
    /// Migrated live database at `dir/live` (no file extension on purpose).
    pub fn new(dir: &Path) -> Self {
        let db = dir.join("live");
        let ms = [
            Migration::new("backups", 1, MIGRATION_V1).unwrap(),
            Migration::new("backups", 2, MIGRATION_V2).unwrap(),
            Migration::new("backups", 3, MIGRATION_V3).unwrap(),
            Migration::new("demo", 1, DEMO).unwrap(),
        ];
        migrate::run(&db, &ms).unwrap();
        let store = Store::open(&db).unwrap();
        let identity = x25519();
        Self {
            db,
            store,
            identity,
            alerts: Arc::default(),
        }
    }

    pub fn config(&self) -> Config {
        let recipient = self.identity.to_public().to_string();
        let work = self.db.with_file_name("work");
        std::fs::create_dir_all(&work).unwrap();
        Config::new(&self.db, &recipient).unwrap().work_dir(work)
    }

    pub fn runner(&self, objects: Arc<dyn ObjectStore + Send + Sync>) -> Runner {
        let alerts = Arc::clone(&self.alerts);
        let sink: AlertSink = Arc::new(move |a: &Alert| alerts.lock().unwrap().push(a.clone()));
        Runner::new(self.store.clone(), objects, self.config(), sink)
    }

    pub fn insert(&self, n: usize) {
        self.store
            .write(|c| {
                for i in 0..n {
                    c.execute(
                        "INSERT INTO demo_rows (body) VALUES (?1)",
                        params![format!("row {i}")],
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    pub fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    }
}

/// A drill over `objects` rooted at `dir/drills`, sharing the fixture's alert list.
pub fn drill(fx: &Fixture, dir: &Path, objects: Arc<dyn ObjectStore + Send + Sync>) -> Drill {
    drill_with(fx, dir, objects, fx.identity.clone())
}

/// Like [`drill`] but opening with `identity`.
pub fn drill_with(
    fx: &Fixture,
    dir: &Path,
    objects: Arc<dyn ObjectStore + Send + Sync>,
    identity: age::x25519::Identity,
) -> Drill {
    let alerts = Arc::clone(&fx.alerts);
    let sink: AlertSink = Arc::new(move |a: &Alert| alerts.lock().unwrap().push(a.clone()));
    let id: Arc<dyn age::Identity + Send + Sync> = Arc::new(identity);
    Drill::new(fx.store.clone(), objects, dir.join("drills"), id, sink)
}

/// A local backups bucket under `dir/bucket`.
pub fn bucket(dir: &Path) -> Arc<LocalStore> {
    let root = dir.join("bucket");
    std::fs::create_dir_all(&root).unwrap();
    Arc::new(LocalStore::new(root).unwrap())
}

/// Row `(status, sha256, object_key, size)` of the newest run.
pub fn last_run(store: &Store) -> (String, Option<String>, Option<String>, Option<i64>) {
    store
        .read(|c| {
            c.one(
                "SELECT status, sha256, object_key, size FROM backups_runs
                 ORDER BY started_at DESC, id DESC LIMIT 1",
                [],
            )
        })
        .unwrap()
}

/// A runtime-only classic x25519 identity (never stored). age 0.13 deprecates x25519
/// for new keys; backups still seal to the owner's existing `age1...` key (REL-24b).
#[expect(
    deprecated,
    reason = "backups keep classic x25519 owner keys (REL-24b)"
)]
pub fn x25519() -> age::x25519::Identity {
    age::x25519::Identity::generate()
}
