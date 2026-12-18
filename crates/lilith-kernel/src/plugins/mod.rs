//! Plugin registry and lifecycle (card P4-02).
//! - [`Plugins::load`]: registers compiled plugins through `lilith_sdk::Registry`
//!   (manifest, capabilities, additive lint, table ownership) and resolves `requires`:
//!   a missing dependency or a cycle is a typed error naming the plugins.
//! - Enabled state lives in `kernel_plugins`, read live: routes pass a per-request gate
//!   (404 when disabled, then deny by default: [`Caller`]); jobs/events: enabled only.
//! - [`Plugins::enable`]: dependencies must be enabled, then the plugin's migrations run
//!   through the [`Migrator`] (K1-03 runner); any refusal leaves the plugin disabled.
//! - [`Plugins::disable`]: flips the flag only. Nothing is deleted, ever.
//! - Permissions (A2-10): with a [`PermRegistry`], enable registers the manifest's
//!   `[[permissions]]` and disable makes them inert ([`perms`]).

mod contrib;
mod deps;
mod error;
mod gate;
mod lifecycle;
mod migrator;
pub mod perms;
pub mod ports;
mod ports_ctx;
#[cfg(test)]
mod ports_tests;
mod shared;
pub mod state;
mod sync;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_life;
#[cfg(test)]
mod tests_mem;
#[cfg(test)]
mod tests_perms;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use lilith_sdk::{Manifest, Plugin, Registry, Warning};
use lilith_store::Store;

pub use error::Error;
pub use gate::Caller;
pub use migrator::{FileMigrator, Migrator, Step};
pub use perms::{PermDecl, PermRegistry};
pub use ports_ctx::CtxError;

struct Entry {
    plugin: Arc<dyn Plugin>,
    /// One-plugin SDK registry, always on: builds contributions; the database gates use.
    reg: Registry,
}

/// The compiled plugins of one product, in dependency order.
#[allow(missing_debug_implementations)] // holds `dyn Plugin`; see `ids()`.
pub struct Plugins {
    store: Store,
    migrator: Box<dyn Migrator>,
    entries: BTreeMap<String, Entry>,
    order: Vec<String>,
    perms: Option<Box<dyn PermRegistry>>,
    /// Ids whose `on_enable` hook is running: their own ctx works, routes stay off.
    enabling: Mutex<BTreeSet<String>>,
}

impl Plugins {
    /// Ensure the plugins table, register every plugin and resolve dependencies.
    /// Returns warnings for the host to print. New plugins start disabled.
    pub fn load(
        store: Store,
        migrator: Box<dyn Migrator>,
        plugins: Vec<Arc<dyn Plugin>>,
    ) -> Result<(Self, Vec<Warning>), Error> {
        let owner = state::OWNER.to_string();
        let migrate = |source| Error::Migrate {
            plugin: owner.clone(),
            source,
        };
        migrator
            .apply(&state::steps().map_err(migrate)?)
            .map_err(migrate)?;
        let (mut entries, mut warnings, mut graph) = (BTreeMap::new(), Vec::new(), BTreeMap::new());
        for plugin in plugins {
            let mut reg = Registry::new();
            warnings.extend(reg.register(Box::new(shared::Shared(plugin.clone())))?);
            let id = reg.ids()[0].to_string();
            reg.enable(&id)?;
            if entries.contains_key(&id) {
                return Err(lilith_sdk::Error::Duplicate(id).into());
            }
            contrib::admit(&entries, manifest(&reg))?;
            graph.insert(id.clone(), manifest(&reg).requires.clone());
            entries.insert(id, Entry { plugin, reg });
        }
        let order = deps::resolve(&graph)?;
        Ok((
            Self {
                store,
                migrator,
                entries,
                order,
                perms: None,
                enabling: Mutex::default(),
            },
            warnings,
        ))
    }

    /// Register and switch plugin permissions through `perms` on enable/disable.
    pub fn with_perms(mut self, perms: Box<dyn PermRegistry>) -> Self {
        self.perms = Some(perms);
        self
    }

    /// Registered ids in dependency order (dependencies first).
    pub fn ids(&self) -> &[String] {
        &self.order
    }

    pub fn manifest(&self, id: &str) -> Option<&Manifest> {
        self.entries.get(id).map(|e| manifest(&e.reg))
    }

    /// Live read from the database.
    pub fn is_enabled(&self, id: &str) -> Result<bool, Error> {
        Ok(state::enabled(&self.store, id)?)
    }

    fn entry(&self, id: &str) -> Result<&Entry, Error> {
        self.entries
            .get(id)
            .ok_or_else(|| Error::Unknown(id.into()))
    }
}

fn manifest(reg: &Registry) -> &Manifest {
    let id = reg.ids()[0];
    reg.manifest(id).expect("registry holds exactly one plugin")
}
