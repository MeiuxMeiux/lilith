//! Shared apply fixtures: a counting ledger (every paid request reserves before it
//! could leave, so it doubles as a request counter), a fixed fake signing key (no
//! vault, no secret) and replay egress over tests/fixtures/lifecycle.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lilith_egress::{Egress, Ledger, LedgerRefusal, Registry, Reservation};

use super::{diff, Lifecycle, Plan, Target};
use crate::naming::{BucketKind, ProvisionToken, TokenScope};
use crate::r2::{R2Config, Sigv4Source};
use crate::{GcsConfig, SigningKey};
#[derive(Debug, Default)]
pub(super) struct Count(pub(super) AtomicUsize);

impl Ledger for Count {
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Reservation {
            id: capability.to_string(),
            cents,
        })
    }
    fn settle(&self, _r: Reservation, _sent: bool) {}
}

#[derive(Debug)]
pub(super) struct Fake;

impl Sigv4Source for Fake {
    fn access_key_id(&self) -> &str {
        "NOCTURNETESTKEYID"
    }
    fn signing_key(&self, _d: &str, _r: &str, _s: &str) -> crate::Result<SigningKey> {
        SigningKey::new(vec![7; 32])
    }
}

pub(super) const HUMAN: ProvisionToken = ProvisionToken {
    scope: TokenScope::Human,
};

pub(super) fn egress(caps: [lilith_egress::Capability; 2], ledger: Arc<dyn Ledger>) -> Arc<Egress> {
    let reg = caps.into_iter().fold(Registry::new(), Registry::with);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lifecycle");
    Arc::new(Egress::replay(reg, ledger, dir))
}

pub(super) fn r2(kind: BucketKind, ledger: Arc<dyn Ledger>) -> Target {
    let cfg = R2Config::new(
        "nocturne.r2.example",
        &format!("nocturne-{}", kind.suffix()),
    );
    Target::r2(
        &cfg,
        egress(cfg.capabilities(1 << 16), ledger),
        Arc::new(Fake),
    )
    .with_clock(|| 1_795_057_445)
}

pub(super) fn gcs(kind: BucketKind, ledger: Arc<dyn Ledger>) -> Target {
    let cfg = GcsConfig::new(&format!("nocturne-{}", kind.suffix()));
    Target::gcs(
        &cfg,
        egress(cfg.capabilities(1 << 16), ledger),
        Arc::new(Fake),
    )
    .with_clock(|| 1_795_057_445)
}

pub(super) fn plan(kind: BucketKind) -> Plan {
    let b = format!("nocturne-{}", kind.suffix());
    diff(&[], &Lifecycle::desired(&b, kind).unwrap())
}

pub(super) fn run<T>(f: impl std::future::Future<Output = T>) -> T {
    let mut b = tokio::runtime::Builder::new_current_thread();
    b.enable_all().build().unwrap().block_on(f)
}
