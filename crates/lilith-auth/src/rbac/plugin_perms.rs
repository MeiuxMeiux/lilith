//! Plugin-declared permissions (card A2-10): register on install/enable, switch inert on
//! disable. Rows are only inserted or flipped; nothing is ever deleted.
//!
//! A plugin may only declare `<ns>.<name>` where `<ns>` is its id with `-` -> `_`. It
//! can never declare `*`, a core permission, a core namespace or another plugin's id,
//! and its default grants go to built-in roles other than `owner` (owner holds `*`).
//! These are host operations (the kernel calls them while enabling a plugin), not user
//! actions, so they take no actor; the plugin switch itself is the audited step.

use lilith_store::{params, Conn};

use super::check::must_role;
use super::schema_v2::{core_namespaces, CORE};
use super::{valid_name, Error, Result, OWNER};

/// One `[[permissions]]` entry of a plugin manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermDecl {
    pub id: String,
    pub default_roles: Vec<String>,
}

/// The permission namespace of a plugin id (`nocturne-chat` -> `nocturne_chat`).
pub fn plugin_namespace(plugin: &str) -> String {
    plugin.replace('-', "_")
}

fn check(c: &Conn<'_>, plugin: &str, decls: &[PermDecl]) -> Result<()> {
    let ns = plugin_namespace(plugin);
    if plugin == CORE || !valid_name(&ns, 1) || ns.contains('.') {
        return Err(Error::Invalid(format!("plugin id {plugin:?}")));
    }
    if core_namespaces().contains(&ns.as_str()) {
        return Err(Error::PermNotYours(format!("{ns}.*")));
    }
    let prefix = format!("{ns}.");
    for d in decls {
        if !valid_name(&d.id, 2) || !d.id.starts_with(&prefix) {
            return Err(Error::PermNotYours(d.id.clone()));
        }
        let q = "SELECT owner FROM rbac_permissions WHERE id = ?1";
        if let Some((owner,)) = c.opt::<(String,)>(q, [&d.id])? {
            if owner != plugin {
                return Err(Error::PermNotYours(d.id.clone()));
            }
        }
        for r in &d.default_roles {
            if r == OWNER || !must_role(c, r)? {
                return Err(Error::Invalid(format!("default role {r:?} for {}", d.id)));
            }
        }
    }
    Ok(())
}

/// Register `plugin`'s permissions and default grants (additive, idempotent) and make
/// all of its permissions active. Every check runs before the first write; run it in
/// the same transaction as the enable ([`super::in_tx`]).
pub fn register_plugin(c: &Conn<'_>, plugin: &str, decls: &[PermDecl]) -> Result<()> {
    check(c, plugin, decls)?;
    for d in decls {
        c.execute(
            "INSERT OR IGNORE INTO rbac_permissions (id, owner) VALUES (?1, ?2)",
            params![d.id, plugin],
        )?;
        for r in &d.default_roles {
            c.execute(
                "INSERT OR IGNORE INTO rbac_default_grants (role, perm) VALUES (?1, ?2)",
                params![r, d.id],
            )?;
        }
    }
    set_plugin_active(c, plugin, true)
}

/// Make every permission `plugin` registered active (`true`) or inert (`false`).
/// Inert permissions are held by nobody; their rows and grants stay for re-enable.
pub fn set_plugin_active(c: &Conn<'_>, plugin: &str, on: bool) -> Result<()> {
    c.execute(
        "UPDATE rbac_permissions SET active = ?2
         WHERE owner = ?1 AND owner <> 'core' AND active <> ?2",
        params![plugin, on as i64],
    )?;
    Ok(())
}

/// Permissions `plugin` has registered, sorted (for admin views and tests).
pub fn plugin_perms(c: &Conn<'_>, plugin: &str) -> Result<Vec<(String, bool)>> {
    let q = "SELECT id, active FROM rbac_permissions WHERE owner = ?1 AND owner <> 'core'
             ORDER BY id";
    Ok(c.all::<(String, bool)>(q, [plugin])?)
}
