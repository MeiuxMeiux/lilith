//! Boot sync: bring plugins that are already enabled up to this build (migrations, then
//! permissions). Enable does both at the switch; an upgrade never passes the switch again.

use super::perms::decls;
use super::{manifest, migrator, Error, Plugins};

impl Plugins {
    /// Boot: apply the migrations a newer build carries for plugins that are already enabled
    /// ([`Plugins::enable_with`] only runs at the switch). Nothing pending = nothing written;
    /// steps are additive and touch only the plugin's own tables, so order does not matter.
    /// Each plugin is one transaction: a refusal leaves that plugin on its old schema and
    /// still enabled. Disabled plugins stay inert (their next enable migrates them).
    /// Returns one `"<id>: <reason>"` line per plugin that could not be migrated.
    pub fn sync_migrations(&self) -> Vec<String> {
        let mut failed = Vec::new();
        for (id, e) in &self.entries {
            let run = || -> Result<(), Error> {
                if !self.is_enabled(id)? {
                    return Ok(());
                }
                let steps = migrator::plugin_steps(manifest(&e.reg), e.plugin.as_ref())?;
                let plugin = id.to_string();
                self.migrator
                    .apply(&steps)
                    .map_err(|source| Error::Migrate { plugin, source })
            };
            if let Err(why) = run() {
                failed.push(format!("{id}: {why}"));
            }
        }
        failed
    }

    /// Boot: re-register the permissions of every enabled plugin (additive and idempotent:
    /// rows and default grants are only inserted), so a permission a newer build declares
    /// exists on an install that enabled the plugin before. Disabled plugins stay inert.
    /// Returns one `"<id>: <reason>"` line per plugin that could not be synced.
    pub fn sync_perms(&self) -> Vec<String> {
        let Some(r) = &self.perms else {
            return Vec::new();
        };
        let mut failed = Vec::new();
        for (id, e) in &self.entries {
            if !self.is_enabled(id).unwrap_or(false) {
                continue;
            }
            if let Err(why) = r.register(id, &decls(manifest(&e.reg))) {
                failed.push(format!("{id}: {why}"));
            }
        }
        failed
    }
}

#[cfg(test)]
#[path = "tests_sync.rs"]
mod tests_sync;
