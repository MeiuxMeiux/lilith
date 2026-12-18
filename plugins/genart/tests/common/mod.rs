//! Harness: in-memory genart store, a real vault in a temp dir (runtime-only fake keys),
//! the kernel's scoped egress (secret refs swapped host-side, V2-07b) over a counting
//! [`Recorder`] in front of `lilith-egress` in REPLAY mode (hand-written fixtures).
#![allow(dead_code)]

pub mod spend;
mod util;
mod wire;
pub use util::block_on;
use util::statements;
pub use wire::{Granting, Recorder, VecAudit};

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use genart::providers::price::{Pinned, Price};
use genart::providers::{imagerouter, openrouter, TextRequest};
use genart::providers::{CAP_COMPAT, CAP_IMAGE, CAP_MODELS, CAP_TEXT};
use lilith_egress::{Capability, Egress, Ledger, Registry, ZeroCap};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, SecretEgress, VaultSecrets};
use lilith_sdk::caps::{Ctx, Grants, Ports};
use lilith_sdk::{Manifest, Plugin};
use lilith_store::Store;
use lilith_vault::{MasterKey, SecretHandle, Vault};

/// Fictional compat host a "Nocturne" product lists under `[egress]`.
pub const COMPAT_HOST: &str = "llm.nocturne.example";
/// Runtime-only fake key (never in a fixture); the vault holds the raw key (V2-07d).
pub const KEY: &str = "nocturne-fake-provider-key-7d3c";
/// 2026-09-21T13:46:40Z.
pub const NOW: i64 = 1_790_000_000_000;
pub const DAY: i64 = 86_400_000;

/// The compat model a Nocturne product pins by hand.
#[rustfmt::skip]
pub static PIN: &[Pinned] = &[(
    "compat:llm.nocturne.example",
    "nocturne/quill-1",
    Price { in_per_token: 1_000, out_per_token: 2_000, per_image: 0, per_request: 0 },
)];

pub fn text(model: &str) -> TextRequest {
    TextRequest {
        model: model.into(),
        prompt: "Describe the Nocturne harbor at dusk in one line.".into(),
        max_tokens: 64,
        at_ms: NOW,
    }
}

pub struct Fx {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub wire: &'static Recorder,
    pub audit: &'static VecAudit,
    secrets: &'static VaultSecrets,
    scoped: SecretEgress<'static>,
    buckets: Buckets,
    grants: Grants,
}

pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

impl Fx {
    /// Ledger grants every paid call (counted); the product lists the compat host.
    pub fn new(ledger: Arc<dyn Ledger>) -> Self {
        Self::with(ledger, true)
    }

    /// The shipped default: ZeroCap ledger.
    pub fn zero_cap() -> Self {
        Self::with(Arc::new(ZeroCap), true)
    }

    pub fn with(ledger: Arc<dyn Ledger>, list_compat: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.sqlite");
        lilith_vault::install(&db).unwrap();
        let master = MasterKey::load_or_create(dir.path()).unwrap().0;
        let vault = Vault::open(Store::open(&db).unwrap(), master).unwrap();
        for s in [
            openrouter::SECRET,
            imagerouter::SECRET,
            genart::providers::compat::SECRET,
        ] {
            vault.put(s, KEY.as_bytes()).unwrap();
        }
        let store = Store::memory("genart").unwrap();
        for src in genart::Genart.migrations() {
            for stmt in statements(src.sql) {
                store.write(|c| c.execute(&stmt, [])).unwrap();
            }
        }
        let (or, ir) = (openrouter::HOST, imagerouter::HOST);
        let reg = Registry::new()
            .with(Capability::new(CAP_MODELS, &[or, ir]))
            .with(Capability::new(CAP_TEXT, &[or]).paid(1))
            .with(Capability::new(CAP_IMAGE, &[ir]).paid(1))
            .with(Capability::new(CAP_COMPAT, &[COMPAT_HOST]).paid(1));
        let egress = Egress::replay(reg, ledger, fixtures());
        let toml = genart::Genart.manifest();
        let toml = if list_compat {
            toml.replace(
                "\"genart:compat\" = []",
                &format!("\"genart:compat\" = [\"{COMPAT_HOST}\"]"),
            )
        } else {
            toml.to_string()
        };
        let (m, _) = Manifest::parse(&toml).unwrap();
        let wire: &'static Recorder = Box::leak(Box::new(Recorder {
            inner: EgressHttp(egress),
            seen: Mutex::new(Vec::new()),
        }));
        let secrets: &'static VaultSecrets = Box::leak(Box::new(VaultSecrets(vault)));
        let audit: &'static VecAudit = Box::leak(Box::default());
        Self {
            scoped: SecretEgress::new(wire, Some(&secrets.0), audit, &m),
            grants: Grants::from_manifest(&m).unwrap(),
            buckets: Buckets::default(),
            dir,
            store,
            wire,
            audit,
            secrets,
        }
    }

    pub fn ctx(&self) -> Ctx<'_, SecretHandle> {
        let ports = Ports {
            audit: self.audit,
            secrets: self.secrets,
            egress: &self.scoped,
            buckets: &self.buckets,
        };
        Ctx::new(self.grants.clone(), &self.store, ports)
    }

    /// Requests that reached `lilith-egress` (replay) so far.
    pub fn sent(&self) -> usize {
        self.wire.seen.lock().unwrap().len()
    }

    pub fn count(&self, sql: &str) -> i64 {
        self.store.read(|c| c.all::<(i64,)>(sql, [])).unwrap()[0].0
    }
}
