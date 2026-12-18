//! Backups plugin wiring (BETA-E2E-02a): owner-only routes at `/p/backups/*` (status,
//! key, run, drill; step-up on every write) and the `li-backups` panel. Layout under the
//! data dir, made if missing, never removed:
//! - `backups/bucket`: the local backups bucket (sealed `db/<run>.zst.age` objects);
//! - `backups/drills/<id>/restored`: each drill's NEW restored file, left in place;
//! - `tmp`: the temporary plaintext snapshot (deleted by the run when done).
//!
//! The live database (`db/lilith.sqlite`) is only ever snapshotted read-only. The owner's
//! age identity is sealed by the vault for (`backups`, `age-identity`) through a fresh
//! plugin ctx per call; unattached, disabled or ungranted = an error, never a fallback.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Session, Sessions};
use lilith_kernel::config::Loaded;
use lilith_plugin_backups::keys::Sealer;
use lilith_plugin_backups::web::{BackupsWeb, Host, Paths};
use lilith_plugin_backups::{Alert, Backups};
use lilith_sdk::caps::{CapError, Seal};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::{Conn, Store};

use super::Wiring;

/// Plugin id (table prefix, permission namespace, gate key).
pub const ID: &str = "backups";
/// The seal purpose the manifest grants (`seal:age-identity`).
pub const PURPOSE: &str = "age-identity";

/// [`Sealer`] over the vault's seal port for plugin `backups`, purpose [`PURPOSE`].
#[derive(Debug, Clone)]
pub struct VaultKey(pub Wiring);

impl VaultKey {
    fn with<T>(&self, f: impl FnOnce(&Seal<'_>) -> Result<T, CapError>) -> Result<T, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(PURPOSE).map_err(|e| e.to_string())?;
        f(&seal).map_err(|e| e.to_string())
    }
}

impl Sealer for VaultKey {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.seal(plain))
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.open(sealed))
    }
}

/// Host services for the backups routes over lilithd's sessions, store and vault.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct BackupsHost {
    sessions: Sessions,
    store: Store,
    wiring: Wiring,
}

impl Host for BackupsHost {
    fn session(&self, head: &HeaderMap) -> Option<Session> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        self.sessions.resolve(&self.store, token).ok()
    }
    fn sealer(&self) -> Arc<dyn Sealer> {
        Arc::new(VaultKey(self.wiring.clone()))
    }
    fn audit(
        &self,
        c: &Conn<'_>,
        actor: &str,
        action: &str,
        target: &str,
        data: &str,
    ) -> lilith_store::Result<()> {
        crate::audit::append_on(c, actor, action, target, data)
    }
    fn now_ms(&self) -> i64 {
        super::now_ms()
    }
}

/// The data-dir layout above (dirs made if missing).
pub fn paths(loaded: &Loaded) -> Result<Paths, String> {
    let root = loaded.data.backups();
    let bucket = root.join("bucket");
    for d in [&bucket, &root.join("drills"), &loaded.data.tmp()] {
        std::fs::create_dir_all(d).map_err(|e| format!("backups dir: {e}"))?;
    }
    let objects = LocalStore::new(&bucket).map_err(|e| e.to_string())?;
    Ok(Paths {
        db: loaded.data.database(),
        objects: Arc::new(objects),
        drills: root.join("drills"),
        work: loaded.data.tmp(),
        alert: Arc::new(
            |a: &Alert| tracing::warn!(topic = a.topic, id = %a.run_id, error = %a.error, "backups alert"),
        ),
    })
}

/// The backups plugin, routes and panel wired (bare plugin on a wiring failure, so
/// migrations still run and the gate still answers).
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    wiring: &Wiring,
    loaded: &Loaded,
) -> Arc<dyn Plugin> {
    match paths(loaded) {
        Ok(p) => {
            let host = BackupsHost {
                sessions: sessions.clone(),
                store: store.clone(),
                wiring: wiring.clone(),
            };
            Arc::new(BackupsWeb::new(store.clone(), Arc::new(host), p))
        }
        Err(e) => {
            tracing::error!(error = %e, "backups wiring failed; routes off");
            Arc::new(Backups::default())
        }
    }
}
