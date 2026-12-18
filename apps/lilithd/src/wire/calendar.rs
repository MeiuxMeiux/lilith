//! Calendar wiring (DS-15): the plugin over the host store with the feed route at
//! `/p/calendar/feed/<token>.ics`, and the `calendar.sync` job (in [`super::RECURRING`],
//! so it runs on the minute tick; the plugin decides when 10 minutes have passed). The
//! import address is sealed by the vault (purpose `import`) and fetched through the
//! host egress under `calendar:import` (hosts: [`IMPORT_HOSTS`], see
//! [`super::egress_registry`]). A failed sync is banner state, never a gate. Google
//! (DS-43): [`GoogleWire`] and [`VaultKeep`] in [`google`]. The owner sets or clears the
//! address at `/p/calendar/admin/import` (A1-07; gate in [`feed`]).

use std::sync::Arc;

use axum::Router;
use lilith_egress::{EgressError, Request};
use lilith_kernel::config::Loaded;
use lilith_plugin_calendar::{
    Calendar, CalendarPlugin, Fetch, FetchFail, Seal, CAP_IMPORT, SEAL_PURPOSE, SYNC_JOB,
};
use lilith_sdk::{JobHandler, MigrationSrc, Plugin};
use lilith_store::Store;

use super::Wiring;

#[path = "calendar_feed.rs"]
pub mod feed;
#[path = "calendar_google.rs"]
pub mod google; // OH-36: POST /p/calendar/admin/feed-token

pub use google::{google_cap, GoogleWire, VaultKeep};
pub use lilith_plugin_calendar::{IMPORT_HOSTS, PLUGIN as ID};
/// Largest import body (egress cap for [`CAP_IMPORT`]).
pub const MAX_IMPORT_BYTES: u64 = lilith_plugin_calendar::parse::MAX_ICS_BYTES as u64;

/// Seal over the vault's seal port for this plugin; unattached or ungranted = an error.
#[derive(Debug, Clone)]
pub struct VaultSeal(pub Wiring);

impl VaultSeal {
    fn with(
        &self,
        f: impl FnOnce(&lilith_sdk::caps::Seal<'_>) -> Result<Vec<u8>, lilith_sdk::caps::CapError>,
    ) -> Result<Vec<u8>, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(SEAL_PURPOSE).map_err(|e| e.to_string())?;
        f(&seal).map_err(|e| e.to_string())
    }
}

impl Seal for VaultSeal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.seal(plain))
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.open(sealed))
    }
}

/// GET through the host egress (replayed from fixtures in tests).
#[derive(Debug, Clone)]
pub struct EgressFetch(pub Wiring);

impl Fetch for EgressFetch {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchFail> {
        let (_plugins, host) = self.0.get().map_err(|_| FetchFail::Network)?;
        let send = host.egress.0.send(Request::get(CAP_IMPORT, url));
        let resp = match block_on(send).map_err(|_| FetchFail::Network)? {
            Ok(r) => r,
            Err(EgressError::Timeout) => return Err(FetchFail::Timeout),
            Err(EgressError::TooLarge(_)) => return Err(FetchFail::TooLarge),
            Err(_) => return Err(FetchFail::Blocked),
        };
        if resp.status != 200 {
            return Err(FetchFail::Status(resp.status));
        }
        Ok(resp.body)
    }
}

/// Run `f` from the sync job (inside the ticker's blocking task, or a fresh runtime).
fn block_on<F: std::future::Future>(f: F) -> Result<F::Output, ()> {
    match tokio::runtime::Handle::try_current() {
        Ok(h) => Ok(h.block_on(f)),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(f))
            .map_err(|_| ()),
    }
}

/// The wired plugin: manifest and migrations from the crate, routes and the sync job here.
#[allow(missing_debug_implementations)]
pub struct Wired {
    cal: Calendar,
    store: Store,
    wiring: Wiring,
    domain: String,
}

impl Plugin for Wired {
    fn manifest(&self) -> &'static str {
        CalendarPlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        CalendarPlugin.migrations()
    }
    fn routes(&self) -> Option<Router> {
        use lilith_plugin_calendar::{admin, import_admin, router};
        let (cal, gate) = (
            self.cal.clone(),
            Arc::new(feed::HostGate(self.store.clone())),
        );
        let mint = admin(cal.clone(), gate.clone(), &feed::base(&self.domain));
        let seal = Arc::new(VaultSeal(self.wiring.clone()));
        Some(
            router(cal.clone())
                .merge(mint)
                .merge(import_admin(cal, gate, seal)),
        )
    }
    fn jobs(&self) -> Vec<JobHandler> {
        let (cal, store, w) = (self.cal.clone(), self.store.clone(), self.wiring.clone());
        vec![JobHandler::new(SYNC_JOB, move |_| {
            let (f, s) = (EgressFetch(w.clone()), VaultSeal(w.clone()));
            let tz = feed::owner_zone(&store);
            cal.sync(&f, &s, &tz).map(|_| ()).map_err(|e| e.to_string())
        })]
    }
}

/// The calendar plugin over `store`, named after the product and domain.
pub fn plugin(store: &Store, loaded: &Loaded, wiring: &Wiring) -> Arc<dyn Plugin> {
    let cfg = &loaded.config;
    let domain = cfg.domain.clone().unwrap_or_else(|| "localhost".into());
    let cal = Calendar::new(store.clone(), Arc::new(super::now_ms), &cfg.name, &domain);
    Arc::new(Wired {
        cal,
        store: store.clone(),
        wiring: wiring.clone(),
        domain,
    })
}
