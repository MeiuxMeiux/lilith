//! [`Registry`]: validates compiled plugins and hands out the contributions of the
//! enabled ones. It holds no database handle, so disabling can only make a plugin
//! inert; it can never delete its data.

use std::collections::BTreeMap;

use axum::Router;
use lilith_store::migrate::Migration;

use crate::plugin::{Block, CliCommand, EventHandler, JobHandler, McpTool, Panel, Plugin};
use crate::{validate, Error, Manifest, Warning};

struct Entry {
    manifest: Manifest,
    plugin: Box<dyn Plugin>,
    enabled: bool,
}

/// Registered plugins by id. New registrations start disabled.
#[derive(Default)]
pub struct Registry {
    plugins: BTreeMap<String, Entry>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<(&String, bool)> = self.plugins.iter().map(|(k, e)| (k, e.enabled)).collect();
        f.debug_struct("Registry").field("plugins", &ids).finish()
    }
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate `plugin` and register it (disabled). Returns warnings to print.
    pub fn register(&mut self, plugin: Box<dyn Plugin>) -> Result<Vec<Warning>, Error> {
        let (manifest, warnings) = Manifest::parse(plugin.manifest())?;
        let id = manifest.id.clone();
        if self.plugins.contains_key(&id) {
            return Err(Error::Duplicate(id));
        }
        validate::check(&manifest, plugin.as_ref())?;
        let entry = Entry {
            manifest,
            plugin,
            enabled: false,
        };
        self.plugins.insert(id, entry);
        Ok(warnings)
    }

    /// Switch a plugin on; the host then runs [`Registry::migrations`] and mounts routes.
    pub fn enable(&mut self, id: &str) -> Result<(), Error> {
        self.entry(id)?.enabled = true;
        Ok(())
    }

    /// Switch a plugin off: it contributes nothing from now on. Its data is untouched.
    pub fn disable(&mut self, id: &str) -> Result<(), Error> {
        self.entry(id)?.enabled = false;
        Ok(())
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.plugins.get(id).is_some_and(|e| e.enabled)
    }

    pub fn manifest(&self, id: &str) -> Option<&Manifest> {
        self.plugins.get(id).map(|e| &e.manifest)
    }

    /// Registered ids, sorted.
    pub fn ids(&self) -> Vec<&str> {
        self.plugins.keys().map(String::as_str).collect()
    }

    /// Migrations of enabled plugins (validated at registration).
    pub fn migrations(&self) -> Result<Vec<Migration>, Error> {
        let mut out = Vec::new();
        for e in self.enabled() {
            out.extend(validate::migrations(&e.manifest, e.plugin.as_ref())?);
        }
        Ok(out)
    }

    /// Enabled plugins' routes, each nested under `/p/<id>`. Wrap the result (merged
    /// with the product's routes) in kernel `http::with_layers`.
    pub fn router(&self) -> Router {
        self.enabled()
            .fold(Router::new(), |r, e| match e.plugin.routes() {
                Some(routes) => r.nest(&format!("/p/{}", e.manifest.id), routes),
                None => r,
            })
    }

    pub fn jobs(&self) -> Vec<JobHandler> {
        self.collect(|p| p.jobs())
    }
    pub fn events(&self) -> Vec<EventHandler> {
        self.collect(|p| p.events())
    }
    pub fn panels(&self) -> Vec<Panel> {
        self.collect(|p| p.panels())
    }
    pub fn blocks(&self) -> Vec<Block> {
        self.collect(|p| p.blocks())
    }
    pub fn mcp_tools(&self) -> Vec<McpTool> {
        self.collect(|p| p.mcp_tools())
    }
    pub fn cli(&self) -> Vec<CliCommand> {
        self.collect(|p| p.cli())
    }

    fn collect<T>(&self, f: impl Fn(&dyn Plugin) -> Vec<T>) -> Vec<T> {
        self.enabled().flat_map(|e| f(e.plugin.as_ref())).collect()
    }

    fn enabled(&self) -> impl Iterator<Item = &Entry> {
        self.plugins.values().filter(|e| e.enabled)
    }

    fn entry(&mut self, id: &str) -> Result<&mut Entry, Error> {
        self.plugins
            .get_mut(id)
            .ok_or_else(|| Error::Unknown(id.into()))
    }
}
