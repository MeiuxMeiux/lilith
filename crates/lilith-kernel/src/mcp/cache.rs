//! SEC-ML M11: the MCP registry is built once per plugin-state generation and reused.
//! The generation is the `kernel_plugins` rows (id, enabled, version): enable, disable
//! and install all change it, so the next request rebuilds. Each request gets
//! `Registry::fork` (fresh per-call state, no manifest re-parse, no re-check).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use lilith_mcp::Registry;
use lilith_store::{params, Store};

/// One cached registry, keyed by the plugin-state generation it was built for.
#[derive(Default)]
pub struct RegistryCache {
    slot: Mutex<Option<(String, Registry)>>,
    builds: AtomicU64,
}

impl std::fmt::Debug for RegistryCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegistryCache")
            .field("builds", &self.builds())
            .finish_non_exhaustive()
    }
}

/// The current plugin-state generation: one read of `kernel_plugins`.
pub fn generation(store: &Store) -> lilith_store::Result<String> {
    let q = "SELECT COALESCE(group_concat(g, ','), '') FROM (SELECT id || ':' || enabled
        || ':' || version AS g FROM kernel_plugins ORDER BY id)";
    let (g,): (String,) = store.read(|c| c.one(q, params![]))?;
    Ok(g)
}

impl RegistryCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The registry for the current generation, building it with `build` only when the
    /// generation moved (or nothing is cached). A failed build is not cached.
    pub fn get(
        &self,
        store: &Store,
        build: impl FnOnce() -> Result<Registry, String>,
    ) -> Result<Registry, String> {
        let now = generation(store).map_err(|e| format!("plugin generation: {e}"))?;
        let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((g, reg)) = slot.as_ref() {
            if *g == now {
                return Ok(reg.fork());
            }
        }
        let reg = build()?;
        self.builds.fetch_add(1, Ordering::Relaxed);
        let out = reg.fork();
        *slot = Some((now, reg));
        Ok(out)
    }

    /// How many registries were built (tests: two requests, one build).
    pub fn builds(&self) -> u64 {
        self.builds.load(Ordering::Relaxed)
    }
}
