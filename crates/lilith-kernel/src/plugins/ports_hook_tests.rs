//! SEC1-P5: `on_enable` runs before the switch. Inside the hook the plugin uses its own
//! ports (ctx + walled store write) while it still reads disabled (gate 404); a refusing
//! hook leaves it off, its ctx refused again, and nothing answered.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use lilith_sdk::{MigrationSrc, Plugin};
use lilith_store::{migrate, Store};
use lilith_vault::{MasterKey, Vault};

use super::super::ports::{EgressHttp, Host, StoreAudit, VaultSecrets};
use super::super::{CtxError, Error, FileMigrator, Plugins};
use super::{buckets, egress, NOTES};
use crate::audit;

struct Rig {
    plugins: Plugins,
    host: Host,
}

/// Writes a row through its own ctx, records "enabled?" seen inside, then obeys `ok`.
#[derive(Default)]
struct Hook {
    rig: OnceLock<Weak<Rig>>,
    ok: AtomicBool,
    seen: Mutex<Vec<bool>>,
}

impl Plugin for Hook {
    fn manifest(&self) -> &'static str {
        Box::leak(NOTES.to_string().into_boxed_str())
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let sql = "CREATE TABLE nocturne_notes_items (id INTEGER PRIMARY KEY, body TEXT)";
        vec![MigrationSrc { version: 1, sql }]
    }
    fn on_enable(&self) -> Result<(), String> {
        let rig = self.rig.get().and_then(Weak::upgrade).ok_or("no rig")?;
        let on = rig.plugins.is_enabled("nocturne-notes").unwrap();
        self.seen.lock().unwrap().push(on);
        let ctx = rig.plugins.ctx("nocturne-notes", &rig.host);
        let ctx = ctx.map_err(|e| e.to_string())?;
        let ins = "INSERT INTO nocturne_notes_items (body) VALUES ('hook')";
        ctx.execute(ins, &[]).map_err(|e| e.to_string())?;
        match self.ok.load(SeqCst) {
            true => Ok(()),
            false => Err("signer unavailable".into()),
        }
    }
}

fn rig(hook: &Arc<Hook>) -> (tempfile::TempDir, Store, Arc<Rig>) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite");
    let mut ms = vec![audit::migration().unwrap()];
    ms.extend(lilith_vault::migrations());
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let ps = vec![hook.clone() as Arc<dyn Plugin>];
    let (plugins, _) = Plugins::load(store.clone(), Box::new(FileMigrator(db)), ps).unwrap();
    let master = MasterKey::load_or_create(dir.path()).unwrap().0;
    let host = Host {
        audit: StoreAudit(store.clone()),
        secrets: VaultSecrets(Vault::open(store.clone(), master).unwrap()),
        egress: EgressHttp(egress(dir.path())),
        buckets: buckets(dir.path()),
    };
    let rig = Arc::new(Rig { plugins, host });
    hook.rig.set(Arc::downgrade(&rig)).ok().unwrap();
    (dir, store, rig)
}

#[test]
fn hook_uses_its_ports_while_disabled_and_a_refusal_leaves_it_off() {
    let hook = Arc::new(Hook::default());
    let (_dir, store, rig) = rig(&hook);
    let (p, id) = (&rig.plugins, "nocturne-notes");
    let err = p.enable(id).unwrap_err();
    assert!(
        matches!(&err, Error::Hook { plugin, .. } if plugin == id),
        "{err}"
    );
    assert!(!p.is_enabled(id).unwrap(), "refused = off: gate 404s");
    let off = p.ctx(id, &rig.host).err();
    assert!(
        matches!(off, Some(CtxError::Disabled(_))),
        "hook window closed"
    );
    hook.ok.store(true, SeqCst);
    p.enable(id).unwrap();
    assert!(p.is_enabled(id).unwrap());
    assert!(p.ctx(id, &rig.host).is_ok());
    assert_eq!(
        *hook.seen.lock().unwrap(),
        [false, false],
        "disabled during hook"
    );
    let q = "SELECT count(*) FROM nocturne_notes_items";
    let n: (i64,) = store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(n.0, 2, "both hook runs reached their own table");
}
