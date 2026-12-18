//! Lifecycle tests: data survives disable, refused migrations keep a plugin disabled,
//! dependency order is enforced both ways, the enable hook runs once per enable.

use std::sync::Arc;

use lilith_sdk::Plugin;
use lilith_store::params;

use super::tests::{load, note};
use super::Error;

const DROP_COLUMN: &str = include_str!("fixtures/drop_column.sql.fx");

#[test]
fn disable_then_enable_keeps_rows() {
    let (p, store) = load(vec![note("nocturne-notes", &[])]).unwrap();
    p.enable("nocturne-notes").unwrap();
    let ins = "INSERT INTO nocturne_notes_items (body) VALUES (?1)";
    store
        .write(|c| c.execute(ins, params!["first light"]))
        .unwrap();
    p.disable("nocturne-notes").unwrap();
    p.enable("nocturne-notes").unwrap();
    let q = "SELECT body FROM nocturne_notes_items";
    let rows: Vec<(String,)> = store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(rows, vec![("first light".to_string(),)]);
    let q = "SELECT count(*) FROM kernel_plugins WHERE id = ?1";
    let n: (i64,) = store.read(|c| c.one(q, params!["nocturne-notes"])).unwrap();
    assert_eq!(n.0, 1, "disable updates the row, never deletes it");
}

#[test]
fn non_additive_migration_is_refused_at_enable() {
    let n = note("nocturne-notes", &[]);
    let (p, store) = load(vec![n.clone() as Arc<dyn Plugin>]).unwrap();
    *n.sql.lock().unwrap() = DROP_COLUMN;
    let err = p.enable("nocturne-notes").unwrap_err();
    assert!(err.to_string().contains("nocturne-notes"), "{err}");
    assert!(
        matches!(err, Error::Sdk(lilith_sdk::Error::Migration { .. })),
        "{err}"
    );
    assert!(!p.is_enabled("nocturne-notes").unwrap());
    let q = "SELECT count(*) FROM sqlite_master WHERE name = 'nocturne_notes_items'";
    let t: (i64,) = store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(t.0, 0, "nothing applied");
}

#[test]
fn enable_needs_dependencies_and_disable_respects_dependents() {
    let ps: Vec<Arc<dyn Plugin>> =
        vec![note("nocturne-a", &["nocturne-b"]), note("nocturne-b", &[])];
    let (p, _) = load(ps).unwrap();
    let err = p.enable("nocturne-a").unwrap_err();
    assert!(
        matches!(&err, Error::DependencyDisabled { plugin, dependency }
        if plugin == "nocturne-a" && dependency == "nocturne-b"),
        "{err}"
    );
    p.enable("nocturne-b").unwrap();
    p.enable("nocturne-a").unwrap();
    let err = p.disable("nocturne-b").unwrap_err();
    assert!(
        matches!(&err, Error::RequiredBy { plugin, by }
        if plugin == "nocturne-b" && by == "nocturne-a"),
        "{err}"
    );
    p.disable("nocturne-a").unwrap();
    p.disable("nocturne-b").unwrap();
    assert!(matches!(p.enable("nocturne-x"), Err(Error::Unknown(_))));
}

#[test]
fn file_migrator_runs_the_k1_03_runner() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite3");
    let store = lilith_store::Store::open(&db).unwrap();
    let m = Box::new(super::FileMigrator(db.clone()));
    let ps: Vec<Arc<dyn Plugin>> = vec![note("nocturne-notes", &[])];
    let (p, _) = super::Plugins::load(store.clone(), m, ps).unwrap();
    p.enable("nocturne-notes").unwrap();
    let q = "SELECT count(*) FROM _migrations WHERE plugin = ?1";
    let n: (i64,) = store.read(|c| c.one(q, params!["nocturne-notes"])).unwrap();
    assert_eq!(n.0, 1);
    assert!(p.is_enabled("nocturne-notes").unwrap());
}

/// A Note whose `on_enable` hook records whether the plugin reads enabled while it runs
/// (SEC1-P5: the gate would 404) and refuses while `ok` is false (W1-13b).
struct Hooked {
    note: Arc<super::tests::Note>,
    ok: std::sync::atomic::AtomicBool,
    store: std::sync::OnceLock<lilith_store::Store>,
    seen: std::sync::Mutex<Vec<bool>>,
}

impl Plugin for Hooked {
    fn manifest(&self) -> &'static str {
        self.note.manifest()
    }
    fn migrations(&self) -> Vec<lilith_sdk::MigrationSrc> {
        self.note.migrations()
    }
    fn on_enable(&self) -> Result<(), String> {
        let on = super::state::enabled(self.store.get().unwrap(), "nocturne-keys").unwrap();
        self.seen.lock().unwrap().push(on);
        match self.ok.load(std::sync::atomic::Ordering::SeqCst) {
            true => Ok(()),
            false => Err("signer unavailable".into()),
        }
    }
}

#[test]
fn enable_hook_runs_before_the_switch_and_a_refusal_keeps_it_off() {
    let h = Arc::new(Hooked {
        note: note("nocturne-keys", &[]),
        ok: false.into(),
        store: Default::default(),
        seen: Default::default(),
    });
    let (p, store) = load(vec![h.clone() as Arc<dyn Plugin>]).unwrap();
    h.store.set(store.clone()).unwrap();
    let err = p.enable("nocturne-keys").unwrap_err();
    assert!(
        matches!(&err, Error::Hook { plugin, .. } if plugin == "nocturne-keys"),
        "{err}"
    );
    assert!(!p.is_enabled("nocturne-keys").unwrap(), "refused = off");
    let q = "SELECT count(*) FROM nocturne_keys_items";
    assert!(
        store.read(|c| c.one::<(i64,)>(q, [])).is_ok(),
        "migrations kept"
    );
    h.ok.store(true, std::sync::atomic::Ordering::SeqCst);
    p.enable("nocturne-keys").unwrap();
    p.disable("nocturne-keys").unwrap();
    p.enable("nocturne-keys").unwrap();
    assert!(p.is_enabled("nocturne-keys").unwrap());
    let seen = h.seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![false; 3],
        "once per attempt, always while disabled"
    );
}
