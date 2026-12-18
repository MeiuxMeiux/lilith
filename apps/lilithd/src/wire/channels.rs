//! Channels wiring (CHAN-MOUNT): the plugin's outbox over a store handle walled to
//! `channels_`, recipient and body sealed by the vault (`seal:outbox`, derived per plugin
//! and purpose, opened from a fresh plugin ctx per call), and the `channels.send` job:
//! each minute tick puts crashed `sending` rows back and runs one worker step. The ONLY
//! adapter is [`Loopback`] (in memory, nothing leaves the process); a real platform needs
//! keeper credentials and is not wired. Feature `channels`, off by default: no routes,
//! and disabled means inert (the tick holds the kind, nothing deletes).

use std::sync::Arc;

use lilith_plugin_channels::{
    Caps, ChannelsPlugin, Loopback, Outbox, Registry, Seal, Stepped, Worker,
};
use lilith_sdk::{JobHandler, MigrationSrc, Plugin};
use lilith_store::{PluginStore, Store};

use super::Wiring;

/// Plugin id (gate key, seal namespace).
pub const ID: &str = lilith_plugin_channels::PLUGIN;
/// Channels' table prefix.
pub const PREFIX: &str = "channels_";
/// The seal purpose (manifest capability `seal:outbox`).
pub const PURPOSE: &str = "outbox";
/// The drain job (in [`super::RECURRING`]).
pub const SEND_JOB: &str = super::CHANNELS_JOB;
/// The loopback adapter's kind (an outbox row's `channel`).
pub const LOOPBACK: &str = "loopback";
/// Rows one tick delivers at most.
pub const PER_TICK: u32 = 50;

/// [`Seal`] over the vault's seal port for plugin `channels`, purpose [`PURPOSE`].
/// Unattached, disabled or ungranted = an error (the row holds), never a fallback key.
#[derive(Debug, Clone)]
pub struct VaultSeal(pub Wiring);

impl VaultSeal {
    fn with(
        &self,
        f: impl FnOnce(&lilith_sdk::caps::Seal<'_>) -> Result<Vec<u8>, lilith_sdk::caps::CapError>,
    ) -> Result<Vec<u8>, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(PURPOSE).map_err(|e| e.to_string())?;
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

/// The outbox over `store` (walled to [`PREFIX`]), sealed through `wiring`.
pub fn outbox(store: &Store, wiring: &Wiring) -> Outbox {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let h = PluginStore::new(store.clone(), PREFIX).expect("channels prefix");
    Outbox::new(
        h,
        Arc::new(VaultSeal(wiring.clone())),
        Arc::new(super::now_ms),
    )
}

/// The adapters: [`Loopback`] only (plain text, no caps).
pub fn adapters() -> Registry {
    Registry::default().with(Arc::new(Loopback::new(LOOPBACK, Caps::default())))
}

/// One drain: requeue rows a crash left `sending`, then deliver up to [`PER_TICK`].
pub fn drain(worker: &Worker) -> Result<Stepped, String> {
    worker.outbox.recover().map_err(|e| e.to_string())?;
    worker.step(PER_TICK).map_err(|e| e.to_string())
}

/// The channels plugin with the drain job; manifest and migrations are the crate's.
#[allow(missing_debug_implementations)] // holds adapters
pub struct Wired(Arc<Worker>);

impl Plugin for Wired {
    fn manifest(&self) -> &'static str {
        ChannelsPlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        ChannelsPlugin.migrations()
    }
    fn jobs(&self) -> Vec<JobHandler> {
        let w = self.0.clone();
        vec![JobHandler::new(SEND_JOB, move |_| drain(&w).map(|_| ()))]
    }
}

/// The plugin over `store`, sealed through `wiring`, draining into [`adapters`].
pub fn plugin(store: &Store, wiring: &Wiring) -> Arc<dyn Plugin> {
    let w = Worker::new(outbox(store, wiring), adapters());
    Arc::new(Wired(Arc::new(w)))
}
