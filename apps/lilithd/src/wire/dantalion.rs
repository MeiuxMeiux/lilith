//! Dantalion wiring (W7-02): the plugin over a store handle walled to `dantalion_`, the
//! route host (session + CSRF, RBAC read live, settings read live), and the
//! `dantalion.step` job: each minute tick runs up to `steps_per_tick` worker steps.
//! The archive source fetches through lilith-egress under capability
//! `dantalion:archive`, whose ONE allowed host is the origin in the `archive_base`
//! setting (empty = archive off: every page fails "archive off", no request leaves).
//! Dump files stay a CLI/offline path. Feature `dantalion`, off by default.
#![cfg(feature = "dantalion")]

use std::path::PathBuf;
use std::sync::Arc;

use lilith_auth::session::Sessions;
use lilith_egress::{Capability, Egress, Ledger, Registry, Request};
use lilith_plugin_dantalion::settings::{parse, Settings};
use lilith_plugin_dantalion::{Archive, ArchiveSource, DantalionWeb, Fetch, Source, Worker};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store};

#[path = "dantalion_host.rs"]
mod dantalion_host; // OH-02: folded out of wire/mod.rs (150-line cap)
use dantalion_host::DHost;

/// Plugin id (also its permission namespace and settings key).
pub const ID: &str = "dantalion";
/// Dantalion's table prefix.
pub const PREFIX: &str = "dantalion_";
/// The egress capability the archive source uses.
pub const CAP: &str = "dantalion:archive";
/// The source id a watch names for the archive.
pub const ARCHIVE: &str = "archive";

/// The newest saved settings for the plugin.
pub fn settings(store: &Store) -> Settings {
    parse(dantalion_host::settings_json(store, ID).as_deref())
}

/// GETs through a one-capability egress built from the live `archive_base` setting:
/// replayed from `fixtures` (tests) or live.
#[allow(missing_debug_implementations)]
pub struct EgressFetch {
    store: Store,
    ledger: Arc<dyn Ledger>,
    fixtures: Option<PathBuf>,
}

impl EgressFetch {
    pub fn new(store: Store, ledger: Arc<dyn Ledger>, fixtures: Option<PathBuf>) -> Self {
        Self {
            store,
            ledger,
            fixtures,
        }
    }

    fn egress(&self, host: &str) -> Result<Egress, String> {
        let reg = Registry::new().with(Capability::new(CAP, &[host]));
        match &self.fixtures {
            Some(d) => Ok(Egress::replay(reg, self.ledger.clone(), d.clone())),
            None => Egress::live(reg, self.ledger.clone()).map_err(|e| e.to_string()),
        }
    }
}

impl Fetch for EgressFetch {
    fn get(&self, path_and_query: &str) -> Result<String, String> {
        let base = settings(&self.store).archive_base;
        let Some(host) = base.strip_prefix("https://").filter(|h| !h.is_empty()) else {
            return Err("archive off (no archive_base setting)".into());
        };
        let egress = self.egress(host)?;
        let req = Request::get(CAP, &format!("{base}{path_and_query}"));
        let resp = super::mail::block_on(egress.send(req))?.map_err(|e| e.to_string())?;
        if resp.status != 200 {
            return Err(format!("archive answered {}", resp.status));
        }
        String::from_utf8(resp.body).map_err(|_| "archive body is not utf-8".into())
    }
}

/// Run up to `steps_per_tick` steps with the live settings (pace, paths). The worker
/// never sleeps inside a tick: a step that is not due yet ends the tick.
pub fn tick(archive: &Archive, fetch: Arc<dyn Fetch>, store: &Store) -> Result<usize, String> {
    let s = settings(store);
    let src: Arc<dyn Source> = Arc::new(ArchiveSource::new(ARCHIVE, s.api.clone(), fetch));
    // The gap is honoured by really waiting (the tick runs on a blocking thread);
    // steps are capped so one tick's waits stay under ~50 s.
    let max = s
        .steps_per_tick
        .min((50_000 / s.pace.gap_ms.max(1)).max(1) as usize);
    let sleep = Arc::new(|ms: i64| std::thread::sleep(std::time::Duration::from_millis(ms as u64)));
    let w = Worker::new(archive.clone(), s.pace, sleep).with_source(src);
    let steps = w.run(max).map_err(|e| e.to_string())?;
    Ok(steps.len())
}

/// The plugin over `store`, routes and the step job wired.
pub fn plugin(store: &Store, sessions: &Sessions, ledger: Arc<dyn Ledger>) -> Arc<dyn Plugin> {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("dantalion prefix");
    let archive = Archive::new(handle, Arc::new(super::now_ms));
    let host = DHost::new(sessions.clone(), store.clone());
    let fetch: Arc<dyn Fetch> = Arc::new(EgressFetch::new(store.clone(), ledger, None));
    let (a, s) = (archive.clone(), store.clone());
    let step = Arc::new(move || tick(&a, fetch.clone(), &s).map(|_| ()));
    Arc::new(DantalionWeb::new(archive, Arc::new(host)).with_step(step))
}

/// The MCP host's handler list.
type Tools = Vec<Arc<dyn lilith_mcp::PluginTool<lilith_vault::SecretHandle>>>;

/// W7-03: `handlers` plus Dantalion's MCP tools (bound only while it is enabled).
pub fn with_tools(mut handlers: Vec<(&'static str, Tools)>) -> Vec<(&'static str, Tools)> {
    use lilith_plugin_dantalion::mcp::{Ingest, Staged};
    let t: Tools = vec![Arc::new(Ingest(Arc::new(super::now_ms))), Arc::new(Staged)];
    handlers.push(("dantalion", t));
    handlers
}
