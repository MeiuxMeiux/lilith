//! Plugin permissions (A2-10 follow-up): the kernel `PermRegistry` over lilith-auth RBAC.
//! Enable registers a plugin's `[[permissions]]` (additive) and activates them; disable
//! makes them inert. Rows and default grants are never deleted. Each call is one tx.

use lilith_auth::rbac;
use lilith_kernel::plugins::{PermDecl, PermRegistry};
use lilith_store::Store;

/// Boot: hand `plugins` the RBAC registry, then bring every enabled plugin up to this build:
/// pending migrations first, then its permissions, so an older install gets both.
pub fn attach(
    plugins: lilith_kernel::plugins::Plugins,
    store: &Store,
) -> lilith_kernel::plugins::Plugins {
    let plugins = plugins.with_perms(registry(store));
    // schema first: a permission may belong to a feature whose tables are new in this build
    for f in plugins.sync_migrations() {
        eprintln!("lilithd: plugin migrations not applied: {f}");
    }
    for f in plugins.sync_perms() {
        eprintln!("lilithd: plugin permissions not synced: {f}");
    }
    plugins
}

/// RBAC-backed registry for `Plugins::with_perms`.
#[derive(Debug, Clone)]
pub struct RbacPerms(pub Store);

/// The registry for `store` (boxed, as `Plugins::with_perms` takes it).
pub fn registry(store: &Store) -> Box<dyn PermRegistry> {
    Box::new(RbacPerms(store.clone()))
}

impl PermRegistry for RbacPerms {
    fn register(&self, plugin: &str, perms: &[PermDecl]) -> Result<(), String> {
        // Nothing declared, nothing to register: rbac refuses plugin ids that name a core
        // namespace (`content`) even with no permissions, which would block the enable.
        if perms.is_empty() {
            return Ok(());
        }
        let decls: Vec<rbac::PermDecl> = perms
            .iter()
            .map(|p| rbac::PermDecl {
                id: p.id.clone(),
                default_roles: p.default_roles.clone(),
            })
            .collect();
        rbac::in_tx(&self.0, |c| rbac::register_plugin(c, plugin, &decls))
            .map_err(|e| e.to_string())
    }

    fn set_active(&self, plugin: &str, on: bool) -> Result<(), String> {
        rbac::in_tx(&self.0, |c| rbac::set_plugin_active(c, plugin, on)).map_err(|e| e.to_string())
    }
}
