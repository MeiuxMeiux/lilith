//! Rig: an in-memory store with the coin migration, a recording audit sink, a real vault
//! in a temp dir holding a runtime-only fake token, and the kernel's scoped egress
//! (secret refs swapped host-side) over a counting recorder in front of `lilith-egress`
//! in REPLAY mode (hand-written fixtures; nothing leaves). Fictional "Nocturne" data.
#![allow(dead_code)]

pub mod fake;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lilith_egress::{Capability, Egress, Registry, Request, ZeroCap};
use lilith_kernel::plugins::ports::{EgressHttp, SecretEgress, Wire, WireFuture};
use lilith_plugin_coin::{Coin, CoinWeb, Coins, CAP_REPOINT, TOKEN};
use lilith_sdk::caps::AuditSink as PortAudit;
use lilith_sdk::{Manifest, Plugin};
use lilith_store::{AuditEvent, AuditSink, PluginStore, Store};
use lilith_vault::{MasterKey, Vault};

pub const HOST: &str = "coins.nocturne.example";
/// Runtime-only fake token (never in a fixture or a file).
pub const FAKE: &str = "nocturne-fake-coin-token-41aa";

/// What reached the wire: url, plain headers, secret ref markers.
pub type Seen = (String, Vec<(String, String)>, Vec<String>);

pub struct Recorder {
    inner: EgressHttp,
    pub seen: Mutex<Vec<Seen>>,
}

impl Wire for Recorder {
    fn wire(&self, req: Request) -> WireFuture<'_> {
        let refs = req.secrets().iter().map(|s| s.marker()).collect();
        let row = (req.url.clone(), req.headers.clone(), refs);
        self.seen.lock().unwrap().push(row);
        Box::pin(async move { self.inner.wire(req).await })
    }
}

#[derive(Default)]
pub struct Denials(pub Mutex<Vec<String>>);
impl PortAudit for Denials {
    fn append(&self, _: &str, action: &str, target: &str, _: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(format!("{action}|{target}"));
        Ok(())
    }
}

pub struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub svc: Coins,
    pub events: Arc<Mutex<Vec<AuditEvent>>>,
    pub wire: &'static Recorder,
    pub egress: SecretEgress<'static>,
}

pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

pub fn rig(name: &str) -> Rig {
    let store = Store::memory(name).unwrap();
    for m in CoinWeb::default().migrations() {
        let lines = m.sql.lines().filter(|l| !l.trim_start().starts_with("--"));
        let body = lines.collect::<Vec<_>>().join("\n");
        store
            .write(|c| {
                for stmt in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    c.execute(stmt, [])?;
                }
                Ok(())
            })
            .unwrap();
    }
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = events.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        seen.lock().unwrap().push(e.clone());
        Ok(())
    });
    let handle = PluginStore::new(store.clone(), "coin_")
        .unwrap()
        .with_audit(sink);
    let svc = Coins::new(handle, Arc::new(|| 1_800_000_000_000));
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("vault.sqlite");
    lilith_vault::install(&db).unwrap();
    let master = MasterKey::load_or_create(dir.path()).unwrap().0;
    let vault = Vault::open(Store::open(&db).unwrap(), master).unwrap();
    vault.put(TOKEN, FAKE.as_bytes()).unwrap();
    let reg = Registry::new().with(Capability::new(CAP_REPOINT, &[HOST]));
    let wire: &'static Recorder = Box::leak(Box::new(Recorder {
        inner: EgressHttp(Egress::replay(reg, Arc::new(ZeroCap), fixtures())),
        seen: Mutex::new(Vec::new()),
    }));
    let (m, _) = Manifest::parse(CoinWeb::default().manifest()).unwrap();
    let vault: &'static Vault = Box::leak(Box::new(vault));
    let denials: &'static Denials = Box::leak(Box::default());
    let egress = SecretEgress::new(wire, Some(vault), denials, &m);
    Rig {
        _dir: dir,
        store,
        svc,
        events,
        wire,
        egress,
    }
}

/// A Nocturne coin on `base` with a token, pointing at the listen page.
pub fn coin(slug: &str, base: &str) -> Coin {
    Coin {
        slug: slug.into(),
        label: "Nocturne brass coin".into(),
        provider: base.into(),
        key_id: 7,
        key_slug: "noct".into(),
        token: Some(TOKEN.into()),
        front: Some("/p/media/01JNOCTURNEFRONT/large".into()),
        back: None,
        destination: "https://nocturne.example/listen".into(),
        shown: true,
    }
}

impl Rig {
    pub fn actions(&self) -> Vec<String> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .map(|e| e.action.clone())
            .collect()
    }
    pub fn sent(&self) -> usize {
        self.wire.seen.lock().unwrap().len()
    }
}
