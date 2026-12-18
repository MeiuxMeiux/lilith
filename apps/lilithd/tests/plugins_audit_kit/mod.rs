//! Rig for plugins_audit: test plugins in the kernel registry (plain, a hook that refuses,
//! a dependent) plus a schema plugin for settings; row and trigger helpers.
#![allow(dead_code)]

use std::sync::Arc;

use lilith_kernel::audit::{verify, Verdict};
use lilith_kernel::plugins::{FileMigrator, Plugins};
use lilith_sdk::Plugin;
use lilithd::{app, ui};
use serde_json::Value;

use crate::rig::{self, Rig};

pub struct Fake(pub &'static str, pub bool);

impl Plugin for Fake {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn on_enable(&self) -> Result<(), String> {
        if self.1 {
            Err("Nocturne refuses".into())
        } else {
            Ok(())
        }
    }
    fn settings_schema(&self) -> Option<&'static str> {
        self.0
            .contains("settings =")
            .then_some(include_str!("../fixtures/settings.schema.json"))
    }
}

pub const PLAIN: &str = concat!(
    "id = \"nocturne-plain\"\nname = \"Plain\"\nversion = \"0.2.0\"\nrequires = []\n",
    "api = \"1.0\"\nkind = \"feature\"\ncapabilities = []\n"
);
pub const REFUSER: &str = concat!(
    "id = \"nocturne-refuser\"\nname = \"Refuser\"\nversion = \"0.3.0\"\nrequires = []\n",
    "api = \"1.0\"\nkind = \"feature\"\ncapabilities = []\n"
);
pub const CHILD: &str = concat!("id = \"nocturne-child\"\nname = \"Child\"\nversion = \"0.1.0\"\nrequires = [\"nocturne-plain\"]\n", "api = \"1.0\"\nkind = \"feature\"\ncapabilities = []\n");
pub const EVENTS: &str = concat!("id = \"nocturne-events\"\nname = \"Nocturne events\"\nversion = \"0.1.0\"\nrequires = []\nsettings = \"settings.schema.json\"\n", "api = \"1.0\"\nkind = \"feature\"\ncapabilities = []\n");

/// The booted rig with only our test plugins in the registry and `compiled`.
pub fn rig_with() -> Rig {
    let mut r = rig::rig();
    let list: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(Fake(PLAIN, false)),
        Arc::new(Fake(REFUSER, true)),
        Arc::new(Fake(CHILD, false)),
        Arc::new(Fake(EVENTS, false)),
    ];
    let st = &mut r.booted.state;
    let db = r.booted.loaded.data.database();
    let (p, _) = Plugins::load(st.store.clone(), Box::new(FileMigrator(db)), list.clone()).unwrap();
    st.plugins = Arc::new(p);
    st.compiled = Arc::new(list);
    let assets = ui::Assets::load(&rig::opts(r.dir.path()).ui_dist).unwrap();
    r.app = app(&r.booted, assets);
    r
}

/// `(actor, action, target, data)` of every `plugin.*` row, oldest first.
pub fn rows(r: &Rig) -> Vec<(String, String, String, Value)> {
    let q = "SELECT actor, action, target, data FROM audit_log
             WHERE action LIKE 'plugin.%' ORDER BY seq";
    let raw: Vec<(String, String, String, String)> =
        r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    raw.into_iter()
        .map(|(a, b, t, d)| (a, b, t, serde_json::from_str(&d).unwrap()))
        .collect()
}

pub fn intact(r: &Rig) {
    let v = verify(&r.booted.state.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
}

/// Make every audit append for `action` on `target` fail (so its write must roll back).
pub fn break_audit(r: &Rig, action: &str, target: &str) {
    let q = format!(
        "CREATE TRIGGER no_{n} BEFORE INSERT ON audit_log
         WHEN NEW.action = '{action}' AND NEW.target = '{target}'
         BEGIN SELECT RAISE(ABORT, 'audit refused'); END",
        n = action.replace('.', "_")
    );
    r.booted
        .state
        .store
        .write(|c| c.execute(&q, []).map(|_| ()))
        .unwrap();
}

pub fn enabled(r: &Rig, id: &str) -> bool {
    r.booted.state.plugins.is_enabled(id).unwrap()
}
