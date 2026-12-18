//! Harness: a temp-dir database with the audit log, the vault and two plugins' tables;
//! the real vault, egress (replay fixtures only) and local storage behind the ports.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use lilith_egress::{replay, Capability, Egress, Registry, Response, ZeroCap};
use lilith_kernel::audit;
use lilith_storage::LocalStore;

pub(super) use super::tests_ports::Buckets;
use lilith_store::{migrate, Store};
use lilith_vault::{MasterKey, SecretHandle, Vault};

use crate::caps::*;
use crate::Manifest;

pub(super) const MANIFEST: &str = r#"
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

pub(super) struct Fx {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub vault: Vault,
    pub egress: Egress,
    pub buckets: Buckets,
}

pub(super) struct Audit(pub Store);
impl AuditSink for Audit {
    fn append(&self, actor: &str, action: &str, target: &str, data: &str) -> Result<(), String> {
        let ev = audit::Event {
            actor,
            action,
            target,
            data,
        };
        audit::append(&self.0, ev)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

impl SecretPort for Vault {
    type Handle = SecretHandle;
    fn handle(&self, name: &str) -> Result<SecretHandle, String> {
        Vault::handle(self, name).map_err(|e| e.to_string())
    }
}

impl Fx {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("nocturne.sqlite");
        let mut ms = vec![audit::migration().unwrap()];
        ms.extend(lilith_vault::migrations());
        for (p, t) in [
            ("nocturne-notes", "nocturne_notes_items"),
            ("nocturne-mail", "nocturne_mail_outbox"),
        ] {
            let sql = format!("CREATE TABLE {t} (id INTEGER PRIMARY KEY, body TEXT NOT NULL)");
            ms.push(migrate::Migration::new(p, 1, &sql).unwrap());
        }
        migrate::run(&db, &ms).unwrap();
        let store = Store::open(&db).unwrap();
        let master = MasterKey::load_or_create(dir.path()).unwrap().0;
        let vault = Vault::open(store.clone(), master).unwrap();
        let fixtures = dir.path().join("fixtures");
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
            .with(Capability::new("mail:send", &["api.mail.example"]));
        let egress = Egress::replay(reg, Arc::new(ZeroCap), fixtures);
        let mut buckets = BTreeMap::new();
        for b in ["notes", "mail"] {
            let p: PathBuf = dir.path().join(b);
            std::fs::create_dir(&p).unwrap();
            buckets.insert(b.to_string(), LocalStore::new(&p).unwrap());
        }
        Self {
            dir,
            store,
            vault,
            egress,
            buckets: Buckets(buckets),
        }
    }

    pub fn ctx<'a>(&'a self, audit: &'a Audit) -> Ctx<'a, SecretHandle> {
        let (m, _) = Manifest::parse(MANIFEST).unwrap();
        let ports = Ports {
            audit,
            secrets: &self.vault,
            egress: &self.egress,
            buckets: &self.buckets,
        };
        Ctx::new(Grants::from_manifest(&m).unwrap(), &self.store, ports)
    }

    /// `(actor, action, target)` of every audit row, oldest first.
    pub fn audit_rows(&self) -> Vec<(String, String, String)> {
        let sql = "SELECT actor, action, target FROM audit_log ORDER BY seq";
        self.store.read(|c| c.all(sql, [])).unwrap()
    }
}
