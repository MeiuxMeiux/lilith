//! Plugin-declared RBAC permissions (A2-10). The kernel does not own RBAC: the host
//! hands it a [`PermRegistry`] (backed by `lilith_auth::rbac::{register_plugin,
//! set_plugin_active}`) through [`super::Plugins::with_perms`].
//!
//! Enable registers the manifest's `[[permissions]]` additively and activates them;
//! disable makes them inert (checks return false) before the switch flips. Nothing is
//! deleted; a refusal keeps the plugin disabled.

/// One `[[permissions]]` entry, as handed to the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermDecl {
    pub id: String,
    pub default_roles: Vec<String>,
}

/// Where plugin permissions live (the host's RBAC). Errors are refusals, shown verbatim.
pub trait PermRegistry: Send + Sync {
    /// Register `perms` for `plugin` (additive, idempotent) and make all of the plugin's
    /// permissions active. Must refuse `*`, core and foreign ids before any write.
    fn register(&self, plugin: &str, perms: &[PermDecl]) -> Result<(), String>;
    /// Make every permission of `plugin` active (`true`) or inert (`false`).
    fn set_active(&self, plugin: &str, on: bool) -> Result<(), String>;
}

/// The declarations of a manifest, in order.
pub(crate) fn decls(m: &lilith_sdk::Manifest) -> Vec<PermDecl> {
    m.permissions
        .iter()
        .map(|p| PermDecl {
            id: p.id.clone(),
            default_roles: p.default_roles.clone(),
        })
        .collect()
}
