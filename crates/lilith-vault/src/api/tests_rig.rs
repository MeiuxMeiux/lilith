//! Test rig: one temp database (rbac + sessions + vault + audit), owner and editor,
//! a replay-only egress with a recording ledger, and the app behind the session layer.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::middleware::from_fn_with_state;
use axum::Router;
use lilith_auth::session::http::{layer, SessionState};
use lilith_auth::session::{Policy, Sessions};
use lilith_auth::webauthn::ManualClock;
use lilith_auth::{rbac, session};
use lilith_egress::{Capability, Egress, Ledger, LedgerRefusal, Registry, Request, Reservation};
use lilith_kernel::plugins::ports::StoreAudit;
use lilith_store::{migrate, Conn, Store, Ulid};

use super::{router, AuditOn, Probe, VaultApi};
use crate::{MasterKey, Vault};

pub(super) const VALUE: &str = "nocturne-api-key-5e1f0c9a7b3d";
pub(super) const CAP: &str = "vault.test.nocturne";

struct NoAudit;
impl rbac::AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Every reservation: (capability, cents, sent).
#[derive(Debug, Default)]
pub(super) struct RecLedger(pub Mutex<Vec<(String, u64, Option<bool>)>>);
impl Ledger for RecLedger {
    fn reserve(&self, cap: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let mut v = self.0.lock().unwrap();
        v.push((cap.into(), cents, None));
        Ok(Reservation {
            id: v.len().to_string(),
            cents,
        })
    }
    fn settle(&self, r: Reservation, sent: bool) {
        let i: usize = r.id.parse().unwrap();
        self.0.lock().unwrap()[i - 1].2 = Some(sent);
    }
}

/// The fixture provider: a bearer ping to the fictional Nocturne API.
pub(super) struct NocturneProbe;
impl Probe for NocturneProbe {
    fn request(&self, secret: &[u8]) -> Request {
        let key = String::from_utf8_lossy(secret);
        Request::get(CAP, "https://api.nocturne.example/v1/ping")
            .header("authorization", &format!("Bearer {key}"))
    }
}

pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub app: Router,
    pub sessions: Sessions,
    pub ledger: Arc<RecLedger>,
    pub vault: Arc<Vault>,
    pub owner: Ulid,
    pub editor: Ulid,
}

pub(super) fn rig() -> Rig {
    rig_with(super::tests_write::chain_on)
}

/// The rig with a chosen in-write audit hook (V4 tests force it to fail).
pub(super) fn rig_with(audit_on: AuditOn) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(session::migrations().unwrap());
    migs.extend(crate::migrations());
    migs.push(lilith_kernel::audit::migration().unwrap());
    migrate::run(&db, &migs).unwrap();
    let store = Store::open(&db).unwrap();
    let (owner, editor) = rbac::in_tx(&store, |c| {
        let o = rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")?;
        let e = rbac::create_user(c, &NoAudit, o, "Nocturne Editor", "editor")?;
        Ok((o, e))
    })
    .unwrap();
    let master = MasterKey::load_or_create(dir.path()).unwrap().0;
    let vault = Arc::new(Vault::open(store.clone(), master).unwrap());
    let ledger = Arc::new(RecLedger::default());
    let reg = Registry::new().with(Capability::new(CAP, &["api.nocturne.example"]).paid(0));
    let fx = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/api/fixtures"));
    let mut probes: HashMap<String, Arc<dyn Probe>> = HashMap::new();
    probes.insert("nocturne/api".into(), Arc::new(NocturneProbe));
    let api = VaultApi {
        vault: vault.clone(),
        audit: Arc::new(StoreAudit(store.clone())),
        audit_on,
        egress: Arc::new(Egress::replay(reg, ledger.clone(), fx)),
        probes: Arc::new(probes),
    };
    let clock = ManualClock::at(1_790_000_000_000);
    let sessions = Sessions::new(Policy::default(), Arc::new(clock));
    let st = SessionState {
        store: store.clone(),
        sessions: sessions.clone(),
    };
    let app = router(api).layer(from_fn_with_state(st, layer));
    Rig {
        _dir: dir,
        store,
        app,
        sessions,
        ledger,
        vault,
        owner,
        editor,
    }
}
