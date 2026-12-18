//! Production port adapters for plugin capabilities (card P4-03b).
//!
//! The sdk names the contracts (`lilith_sdk::caps`); these newtypes wire the real host
//! crates behind them: audit log, vault (opaque handles only), `lilith-egress` and
//! `lilith-storage`. [`Host`] bundles one of each; `Plugins::ctx` hands a plugin a
//! `caps::Ctx` over them, limited by its manifest.

use std::collections::BTreeMap;

use lilith_egress::Egress;
use lilith_sdk::caps::{AuditSink, BucketPort, EgressPort, Ports, SecretPort};
use lilith_sdk::caps::{HttpFuture, HttpRequest};
use lilith_storage::{LocalStore, ObjectKey, ObjectStore};
use lilith_store::Store;
use lilith_vault::{SecretHandle, Vault};

use crate::audit;

#[path = "ports_egress.rs"]
mod egress;
#[path = "ports_seal.rs"]
mod seal;
pub use super::ports_ctx::Scoped;
pub use egress::{RefDenied, SecretEgress, Wire, WireFuture, SECRET_REF};

/// Denials land in the hash-chained audit log.
#[derive(Debug, Clone)]
pub struct StoreAudit(pub Store);

impl AuditSink for StoreAudit {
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

/// The vault behind the secret port: names in, opaque `SecretHandle` out. Also the
/// seal port (`ports_seal.rs`): per-plugin, per-purpose keys stay inside the vault.
#[allow(missing_debug_implementations)] // the vault holds the master key
pub struct VaultSecrets(pub Vault);

impl SecretPort for VaultSecrets {
    type Handle = SecretHandle;
    fn handle(&self, name: &str) -> Result<SecretHandle, String> {
        self.0.handle(name).map_err(|e| e.to_string())
    }
    fn seals(&self) -> Option<&dyn lilith_sdk::caps::SealPort> {
        Some(self)
    }
}

/// `lilith-egress` behind the egress port; it re-checks its own host policy and ledger.
#[allow(missing_debug_implementations)]
pub struct EgressHttp(pub Egress);

impl EgressPort for EgressHttp {
    /// Unscoped: headers go out as given (refs are swapped only by [`SecretEgress`]).
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async move { self.wire(to_request(req)?).await })
    }
}

/// sdk request -> egress request; headers are moved over as given.
fn to_request(req: HttpRequest) -> Result<lilith_egress::Request, String> {
    let mut r = lilith_egress::Request::get(&req.capability, &req.url);
    r.method = req.method.parse().map_err(|_| "bad method".to_string())?;
    r.headers = req.headers;
    r.body = req.body;
    Ok(r)
}

/// Every bucket the host has, by name; a plugin reaches one only through its grants.
#[derive(Debug, Default)]
pub struct Buckets(BTreeMap<String, LocalStore>);

impl Buckets {
    pub fn with(mut self, name: &str, store: LocalStore) -> Self {
        self.0.insert(name.to_string(), store);
        self
    }
    fn of(&self, b: &str) -> Result<&LocalStore, String> {
        self.0.get(b).ok_or_else(|| format!("no bucket {b}"))
    }
}

fn key(k: &str) -> Result<ObjectKey, String> {
    ObjectKey::parse(k).map_err(|e| e.to_string())
}

impl BucketPort for Buckets {
    fn put(&self, b: &str, k: &str, bytes: &[u8]) -> Result<(), String> {
        let s = self.of(b)?;
        s.put(&key(k)?, bytes)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    fn get(&self, b: &str, k: &str) -> Result<Vec<u8>, String> {
        self.of(b)?.get(&key(k)?).map_err(|e| e.to_string())
    }
    fn head(&self, b: &str, k: &str) -> Result<Option<u64>, String> {
        let m = self.of(b)?.head(&key(k)?).map_err(|e| e.to_string())?;
        Ok(m.map(|m| m.size))
    }
}

/// The host's real backends, built once at boot and shared by every plugin `Ctx`.
#[allow(missing_debug_implementations)]
pub struct Host {
    pub audit: StoreAudit,
    pub secrets: VaultSecrets,
    pub egress: EgressHttp,
    pub buckets: Buckets,
}

impl Host {
    pub fn ports(&self) -> Ports<'_, SecretHandle> {
        Ports {
            audit: &self.audit,
            secrets: &self.secrets,
            egress: &self.egress,
            buckets: &self.buckets,
        }
    }
}
