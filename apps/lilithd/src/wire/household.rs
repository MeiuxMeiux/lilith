//! Household wiring (DD-02, feature `household`, off by default): the plugin over a store
//! handle walled to `household_` and audited to the kernel chain, its granted
//! `seal:medical` vault handle (opened per call from a fresh plugin ctx; unattached or
//! ungranted = an error, never a fallback key), private photos under `<data>/household`
//! (never the public media dir), and its host: session cookie, live RBAC, display names.
//! [`owns`] / [`kids`] answer guardianship for other wires (waivers signs for dependents).

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_kernel::config::Loaded;
use lilith_plugin_household::{Host, Household, HouseholdPlugin, Sealer, ID, PURPOSE};
use lilith_sdk::caps::{CapError, Seal};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

use super::Wiring;

/// Sessions, live RBAC and display names over lilithd's store.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
struct Live {
    sessions: Sessions,
    store: Store,
}

impl Host for Live {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        Some(s.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn name(&self, member: &str) -> Option<String> {
        let user = member.parse::<Ulid>().ok()?;
        let q = "SELECT display_name FROM users WHERE id = ?1 AND deleted_at IS NULL";
        let row = self.store.read(|c| c.opt::<(String,)>(q, [user]));
        row.ok().flatten().map(|(n,)| n)
    }
}

/// [`Sealer`] over the vault's seal port for plugin `household`, purpose [`PURPOSE`].
#[derive(Debug, Clone)]
pub struct VaultMedical(pub Wiring);

impl VaultMedical {
    fn with<T>(&self, f: impl FnOnce(&Seal<'_>) -> Result<T, CapError>) -> Result<T, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(PURPOSE).map_err(|e| e.to_string())?;
        f(&seal).map_err(|e| e.to_string())
    }
}

impl Sealer for VaultMedical {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.seal(plain))
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.open(sealed))
    }
    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String> {
        self.with(|s| s.mac(domain, data))
    }
}

/// Does `guardian` own dependent `id`? False when the table is absent (plugin never
/// migrated) or on any error: guardianship is never assumed.
pub fn owns(store: &Store, guardian: &str, id: &str) -> bool {
    let q = "SELECT 1 FROM household_dependents WHERE id = ?1 AND guardian_user = ?2";
    let row = store.read(|c| c.opt::<(i64,)>(q, [id, guardian]));
    matches!(row, Ok(Some(_)))
}

/// `guardian`'s dependents as (id, display name), oldest first; empty on any error.
pub fn kids(store: &Store, guardian: &str) -> Vec<(String, String)> {
    let q = "SELECT id, display_name FROM household_dependents \
             WHERE guardian_user = ?1 ORDER BY created, id";
    store
        .read(|c| c.all::<(String, String)>(q, [guardian]))
        .unwrap_or_default()
}

/// The service over `store` (walled, audited), the vault seal and the private photo dir.
pub fn service(store: &Store, loaded: &Loaded, wiring: &Wiring) -> Result<Household, String> {
    let handle = PluginStore::new(store.clone(), "household_").map_err(|e| e.to_string())?;
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let dir = loaded.data.root().join("household");
    std::fs::create_dir_all(&dir).map_err(|e| format!("household dir: {e}"))?;
    let objects = LocalStore::new(&dir).map_err(|e| e.to_string())?;
    Ok(Household::new(
        handle.with_audit(sink),
        Arc::new(VaultMedical(wiring.clone())),
        Arc::new(objects),
        Arc::new(crate::wire::now_ms),
    ))
}

/// The household plugin, its routes wired (bare plugin on a wiring failure, so migrations
/// still run and `/ping` still answers).
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    loaded: &Loaded,
    wiring: &Wiring,
) -> Arc<dyn Plugin> {
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    match service(store, loaded, wiring) {
        Ok(h) => Arc::new(HouseholdPlugin::new(h, Arc::new(live))),
        Err(e) => {
            tracing::error!(error = %e, "household wiring failed; routes off");
            Arc::new(HouseholdPlugin::default())
        }
    }
}
