//! Enable and disable: dependencies, migrations, permissions, hook, then the switch.

use super::perms::decls;
use super::state::{self, no_audit, Audit, Switch};
use super::{manifest, migrator, Error, Plugins};

/// Marks `id` as inside its `on_enable` hook until dropped (also on a panicking hook).
struct Enabling<'a>(&'a Plugins, &'a str);

impl<'a> Enabling<'a> {
    fn start(p: &'a Plugins, id: &'a str) -> Self {
        p.enabling
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.into());
        Self(p, id)
    }
}

impl Drop for Enabling<'_> {
    fn drop(&mut self) {
        let mut set = self.0.enabling.lock().unwrap_or_else(|e| e.into_inner());
        set.remove(self.1);
    }
}

impl Plugins {
    /// Is `id`'s `on_enable` hook running right now? Only its own ctx honours this.
    pub(crate) fn is_enabling(&self, id: &str) -> bool {
        let set = self.enabling.lock().unwrap_or_else(|e| e.into_inner());
        set.contains(id)
    }

    /// [`Plugins::enable_with`] without an audit row.
    pub fn enable(&self, id: &str) -> Result<(), Error> {
        self.enable_with(id, &no_audit)
    }

    /// [`Plugins::disable_with`] without an audit row.
    pub fn disable(&self, id: &str) -> Result<(), Error> {
        self.disable_with(id, &no_audit)
    }

    /// Run the plugin's migrations, register its permissions, run its `on_enable` hook,
    /// and only after the hook returns `Ok` mark it enabled (SEC1-P5): routes stay 404
    /// while the hook runs. A refusal anywhere keeps it disabled with perms inert;
    /// applied migrations stay (additive, never rolled back). `audit` runs inside the
    /// switch's transaction: `"ok"` on the switch on, or `"refused"` on the off write
    /// that records a hook refusal. Earlier refusals write none.
    pub fn enable_with(&self, id: &str, audit: Audit<'_>) -> Result<(), Error> {
        let e = self.entry(id)?;
        let m = manifest(&e.reg);
        for dep in &m.requires {
            if !self.is_enabled(dep)? {
                let (plugin, dependency) = (id.to_string(), dep.clone());
                return Err(Error::DependencyDisabled { plugin, dependency });
            }
        }
        let steps = migrator::plugin_steps(m, e.plugin.as_ref())?;
        let plugin = id.to_string();
        self.migrator
            .apply(&steps)
            .map_err(|source| Error::Migrate { plugin, source })?;
        let refused = |reason| Error::Perms {
            plugin: id.to_string(),
            reason,
        };
        if let Some(r) = &self.perms {
            r.register(id, &decls(m)).map_err(refused)?;
        }
        let inert = || {
            if let Some(r) = &self.perms {
                let _ = r.set_active(id, false); // fail closed
            }
        };
        let sw = |on, outcome| Switch {
            id,
            version: &m.version,
            on,
            outcome,
        };
        let hook = {
            let _enabling = Enabling::start(self, id);
            e.plugin.on_enable()
        };
        if let Err(reason) = hook {
            inert();
            state::set_with(&self.store, sw(false, "refused"), audit)?;
            let plugin = id.to_string();
            return Err(Error::Hook { plugin, reason });
        }
        let on = state::set_with(&self.store, sw(true, "ok"), audit);
        if on.is_err() {
            inert(); // the switch did not flip
        }
        Ok(on?)
    }

    /// Make the plugin's permissions inert, then mark it disabled; refused while an
    /// enabled plugin requires it. `audit` runs inside the switch's transaction.
    pub fn disable_with(&self, id: &str, audit: Audit<'_>) -> Result<(), Error> {
        let m = manifest(&self.entry(id)?.reg);
        for (other, e) in &self.entries {
            if manifest(&e.reg).requires.iter().any(|r| r == id) && self.is_enabled(other)? {
                let (plugin, by) = (id.to_string(), other.clone());
                return Err(Error::RequiredBy { plugin, by });
            }
        }
        if let Some(r) = &self.perms {
            let reason = |reason| Error::Perms {
                plugin: id.to_string(),
                reason,
            };
            r.set_active(id, false).map_err(reason)?;
        }
        let sw = Switch {
            id,
            version: &m.version,
            on: false,
            outcome: "ok",
        };
        Ok(state::set_with(&self.store, sw, audit)?)
    }
}
