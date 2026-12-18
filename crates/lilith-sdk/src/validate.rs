//! Registration checks: capabilities, migration ownership and lint, job kind names,
//! declared permissions.

#[cfg(feature = "host")]
use lilith_store::migrate::Migration;

#[cfg(feature = "host")]
use crate::{owned, Error, Manifest, Plugin};

mod perms;
pub(crate) use perms::permissions;

#[cfg(feature = "host")]
/// Everything [`crate::Registry::register`] refuses, beyond the manifest itself.
pub(crate) fn check(m: &Manifest, p: &dyn Plugin) -> Result<(), Error> {
    for capability in required(p) {
        if !m.capabilities.contains(&capability) {
            let plugin = m.id.clone();
            return Err(Error::MissingCapability { plugin, capability });
        }
    }
    migrations(m, p)?;
    let prefix = format!("{}.", m.id);
    if let Some(j) = p.jobs().into_iter().find(|j| !j.kind.starts_with(&prefix)) {
        let reason = format!("job kind {:?} must start with {prefix:?}", j.kind);
        return Err(Error::Contribution {
            plugin: m.id.clone(),
            reason,
        });
    }
    Ok(())
}

#[cfg(feature = "host")]
/// Explicit capabilities plus those implied by the hooks a plugin uses.
pub(crate) fn required(p: &dyn Plugin) -> Vec<String> {
    let implied = [
        (!p.migrations().is_empty(), "store:own"),
        (p.routes().is_some(), "http:routes"),
        (!p.panels().is_empty(), "admin:panels"),
        (!p.blocks().is_empty(), "blocks"),
        (!p.jobs().is_empty(), "jobs"),
        (!p.events().is_empty(), "events"),
        (!p.mcp_tools().is_empty(), "mcp:tools"),
        (!p.cli().is_empty(), "cli"),
    ];
    let mut caps = p.required_capabilities();
    caps.extend(
        implied
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, c)| c.to_string()),
    );
    caps
}

#[cfg(feature = "host")]
/// Lint (additive only, K1-03) and ownership-check each migration under the plugin id.
pub(crate) fn migrations(m: &Manifest, p: &dyn Plugin) -> Result<Vec<Migration>, Error> {
    let prefix = m.table_prefix();
    p.migrations()
        .into_iter()
        .map(|src| {
            let refuse = |reason: String| Error::Migration {
                plugin: m.id.clone(),
                version: src.version,
                reason,
            };
            owned::check(src.sql, &prefix).map_err(refuse)?;
            Migration::new(&m.id, src.version, src.sql).map_err(|e| refuse(e.to_string()))
        })
        .collect()
}
