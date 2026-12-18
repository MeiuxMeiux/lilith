//! Test harness: in-memory mail store, a real vault in a temp dir (the token is a
//! runtime-only fake), and the plugin's SCOPED egress (kernel `SecretEgress`, V2-07b:
//! secret refs swapped inside the vault boundary) over a recording [`Wire`] that forwards
//! to `lilith-egress` in replay mode (hand-written fixtures, no network, no account).
#![allow(dead_code)]

pub mod admin;
mod hooks;
mod sealer;
mod util;
mod wire;
#[allow(unused_imports)] // each test binary uses a different subset
pub use hooks::{hook, suppressions};
#[allow(unused_imports)]
pub use sealer::MemSealer;
use util::statements;
#[allow(unused_imports)]
pub use util::{block_on, mailer, msg};
pub use wire::{Recorder, VecAudit};

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lilith_egress::{Capability, Egress, Registry, ZeroCap};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, SecretEgress, VaultSecrets};
use lilith_sdk::caps::{Ctx, Grants, Ports};
use lilith_sdk::{Manifest, Plugin};
use lilith_store::Store;
use lilith_vault::{MasterKey, SecretHandle, Vault};
use mail::send::{CAP_BROADCAST, CAP_SEND, HOST, TOKEN_SECRET};

/// Fake, runtime-only token shaped like a server token (fictional product "Nocturne").
pub const TOKEN: &str = "nocturne-fake-postmark-token-5e1f9a";
pub const NOW: i64 = 1_790_000_000_000;

pub struct Fx {
    pub dir: tempfile::TempDir,
    pub store: Store,
    // Leaked once per Fx so the scoped egress can borrow them for 'static (tests only).
    pub secrets: &'static VaultSecrets,
    pub egress: &'static Recorder,
    pub audit: &'static VecAudit,
    /// Seals outbox and suppression addresses (fresh random keys per Fx).
    pub sealer: MemSealer,
    scoped: SecretEgress<'static>,
    buckets: Buckets,
    grants: Grants,
}

impl Fx {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.sqlite");
        lilith_vault::install(&db).unwrap();
        let master = MasterKey::load_or_create(dir.path()).unwrap().0;
        let vault = Vault::open(Store::open(&db).unwrap(), master).unwrap();
        vault.put(TOKEN_SECRET, TOKEN.as_bytes()).unwrap();
        let store = Store::memory("mail").unwrap();
        for src in mail::Mail::default().migrations() {
            for stmt in statements(src.sql) {
                store.write(|c| c.execute(&stmt, [])).unwrap();
            }
        }
        let reg = Registry::new()
            .with(Capability::new(CAP_SEND, &[HOST]))
            .with(Capability::new(CAP_BROADCAST, &[HOST]).paid(1));
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let egress = Egress::replay(reg, Arc::new(ZeroCap), fixtures);
        let (m, _) = Manifest::parse(mail::Mail::default().manifest()).unwrap();
        let egress: &'static Recorder = Box::leak(Box::new(Recorder {
            inner: EgressHttp(egress),
            seen: Mutex::new(Vec::new()),
            store: store.clone(),
            after: Mutex::new(None),
        }));
        let secrets: &'static VaultSecrets = Box::leak(Box::new(VaultSecrets(vault)));
        let audit: &'static VecAudit = Box::leak(Box::default());
        Self {
            scoped: SecretEgress::new(egress, Some(&secrets.0), audit, &m),
            egress,
            dir,
            store,
            secrets,
            audit,
            sealer: MemSealer::new(),
            buckets: Buckets::default(),
            grants: Grants::from_manifest(&m).unwrap(),
        }
    }

    /// A Ctx whose egress is the scoped `SecretEgress` (what `Plugins::scoped` builds).
    pub fn ctx(&self) -> Ctx<'_, SecretHandle> {
        let ports = Ports {
            audit: self.audit,
            secrets: self.secrets,
            egress: &self.scoped,
            buckets: &self.buckets,
        };
        Ctx::new(self.grants.clone(), &self.store, ports)
    }

    /// Run `f` after the n-th egress call returns (1-based count passed in).
    pub fn after_send(&self, f: impl Fn(usize, &Store) + Send + Sync + 'static) {
        *self.egress.after.lock().unwrap() = Some(Box::new(f));
    }
}
