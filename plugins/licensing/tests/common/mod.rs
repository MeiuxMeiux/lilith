//! Test harness: a real vault in a temp dir (seal port), the plugin tables in a
//! file-backed temp database (migrated by the real runner), and a plugin `Ctx`.
//! Egress is a stub that refuses: licensing never calls out. Product: "Nocturne".
#![allow(dead_code)]

use lilith_kernel::plugins::ports::{Buckets, VaultSecrets};
use lilith_sdk::caps::{AuditSink, Ctx, EgressPort, Grants, HttpFuture, HttpRequest, Ports};
use lilith_sdk::{Manifest, Plugin};
use lilith_store::migrate::{run, Migration};
use lilith_store::Store;
use lilith_vault::{MasterKey, SecretHandle, Vault};

pub const PRODUCT: &str = "Nocturne";
/// 2026-09-21T00:00:00Z-ish, unix seconds.
pub const NOW: i64 = 1_790_000_000;
pub const YEAR: i64 = 365 * 86_400;

pub struct NoEgress;
impl EgressPort for NoEgress {
    fn send(&self, _: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async { Err("licensing has no egress".to_string()) })
    }
}

#[derive(Default)]
pub struct NullAudit;
impl AuditSink for NullAudit {
    fn append(&self, _: &str, _: &str, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
}

pub struct Fx {
    pub dir: tempfile::TempDir,
    pub store: Store,
    secrets: VaultSecrets,
    audit: NullAudit,
    egress: NoEgress,
    buckets: Buckets,
    grants: Grants,
}

impl Fx {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let vdb = dir.path().join("vault.sqlite");
        lilith_vault::install(&vdb).unwrap();
        let master = MasterKey::load_or_create(dir.path()).unwrap().0;
        let vault = Vault::open(Store::open(&vdb).unwrap(), master).unwrap();
        let db = dir.path().join("app.sqlite");
        let p = licensing::Licensing;
        let ms: Vec<Migration> = p
            .migrations()
            .iter()
            .map(|m| Migration::new("licensing", m.version, m.sql).unwrap())
            .collect();
        run(&db, &ms).unwrap();
        let (m, _) = Manifest::parse(p.manifest()).unwrap();
        Self {
            store: Store::open(&db).unwrap(),
            dir,
            secrets: VaultSecrets(vault),
            audit: NullAudit,
            egress: NoEgress,
            buckets: Buckets::default(),
            grants: Grants::from_manifest(&m).unwrap(),
        }
    }

    pub fn ctx(&self) -> Ctx<'_, SecretHandle> {
        let ports = Ports {
            audit: &self.audit,
            secrets: &self.secrets,
            egress: &self.egress,
            buckets: &self.buckets,
        };
        Ctx::new(self.grants.clone(), &self.store, ports)
    }
}
