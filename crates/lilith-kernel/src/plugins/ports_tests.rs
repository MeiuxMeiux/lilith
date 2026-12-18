//! Kernel path for plugin caps: a temp-dir database (audit, vault, plugin tables), the
//! registry enabling Nocturne plugins, and the real adapters (egress replay only).

use std::path::Path;
use std::sync::Arc;

use lilith_egress::{replay, Capability, Egress, Registry, Response, ZeroCap};
use lilith_sdk::{MigrationSrc, Plugin};
use lilith_storage::LocalStore;
use lilith_store::{migrate, Store};
use lilith_vault::{MasterKey, Vault};

use super::ports::{Buckets, EgressHttp, Host, StoreAudit, VaultSecrets};
use super::{FileMigrator, Plugins};
use crate::audit;

#[path = "ports_allow.rs"]
mod allow;
#[path = "ports_deny.rs"]
mod deny;
#[path = "ports_hook_tests.rs"]
mod hook;
#[path = "ports_refs.rs"]
mod refs;

pub(super) const NOTES: &str = r#"
id = "nocturne-notes"
name = "Notes"
version = "0.1.0"
api = "1.0"
kind = "feature"
capabilities = ["store:own", "notes:fetch", "storage:notes"]
secrets = ["notes_api_token"]
[egress]
"notes:fetch" = ["api.notes.example"]
"#;
pub(super) const URL: &str = "https://api.notes.example/v1/ping";

/// A test plugin: manifest text and one table migration.
pub(super) struct P(&'static str, &'static str);
fn plugin(manifest: &str, sql: &'static str) -> Arc<dyn Plugin> {
    Arc::new(P(Box::leak(manifest.to_string().into_boxed_str()), sql))
}
impl Plugin for P {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: self.1,
        }]
    }
}

pub(super) struct Fx {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub plugins: Plugins,
    pub host: Host,
}

impl Fx {
    /// Notes plus a second plugin (`nocturne-mail`) whose table and bucket it must not reach.
    pub fn new(notes: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("nocturne.sqlite");
        let mut ms = vec![audit::migration().unwrap()];
        ms.extend(lilith_vault::migrations());
        migrate::run(&db, &ms).unwrap();
        let store = Store::open(&db).unwrap();
        let ps = vec![
            plugin(
                notes,
                "CREATE TABLE nocturne_notes_items (id INTEGER PRIMARY KEY, body TEXT)",
            ),
            plugin(
                &NOTES.replace("notes", "mail"),
                "CREATE TABLE nocturne_mail_items (id INTEGER PRIMARY KEY, body TEXT)",
            ),
        ];
        let m = Box::new(FileMigrator(db.clone()));
        let (plugins, _) = Plugins::load(store.clone(), m, ps).unwrap();
        plugins.enable("nocturne-notes").unwrap();
        let master = MasterKey::load_or_create(dir.path()).unwrap().0;
        let vault = Vault::open(store.clone(), master).unwrap();
        let host = Host {
            audit: StoreAudit(store.clone()),
            secrets: VaultSecrets(vault),
            egress: EgressHttp(egress(dir.path())),
            buckets: buckets(dir.path()),
        };
        Self {
            dir,
            store,
            plugins,
            host,
        }
    }

    /// `(actor, action, target)` of every audit row, oldest first.
    pub fn audit_rows(&self) -> Vec<(String, String, String)> {
        let sql = "SELECT actor, action, target FROM audit_log ORDER BY seq";
        self.store.read(|c| c.all(sql, [])).unwrap()
    }
}

fn egress(dir: &Path) -> Egress {
    let fixtures = dir.join("fixtures");
    std::fs::create_dir(&fixtures).unwrap();
    let resp = Response {
        status: 200,
        url: URL.into(),
        headers: vec![],
        body: b"pong".to_vec(),
    };
    replay::save(&fixtures, "GET", &resp).unwrap();
    let reg = Registry::new()
        .with(Capability::new("notes:fetch", &["api.notes.example"]))
        .with(Capability::new("mail:fetch", &["api.mail.example"]));
    Egress::replay(reg, Arc::new(ZeroCap), fixtures)
}

fn buckets(dir: &Path) -> Buckets {
    ["notes", "mail"]
        .into_iter()
        .fold(Buckets::default(), |b, n| {
            std::fs::create_dir(dir.join(n)).unwrap();
            b.with(n, LocalStore::new(dir.join(n)).unwrap())
        })
}
