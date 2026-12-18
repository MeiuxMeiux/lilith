//! `Plugins::ctx`: the registry hands an enabled plugin a `caps::Ctx` built from its
//! manifest, over the host's real ports (card P4-03b).

use lilith_sdk::caps::{CapError, Ctx, Denied, Grants, DENIED_ACTION};
use lilith_vault::SecretHandle;

use lilith_store::Store;

use super::ports::{Host, SecretEgress};
use super::{Error, Plugins};

/// Why no `Ctx` was handed out.
#[derive(Debug, thiserror::Error)]
pub enum CtxError {
    #[error(transparent)]
    Plugin(#[from] Error),
    /// Disabled means inert: no context, no capabilities.
    #[error("plugin {0}: not enabled")]
    Disabled(String),
    /// The manifest asks for a capability no plugin may hold; audited like any denial.
    #[error(transparent)]
    Denied(CapError),
}

impl Plugins {
    /// A capability-limited context for the enabled plugin `id`, or for `id` inside its
    /// own `on_enable` hook (SEC1-P5: it may use its ports before the switch). Enabled
    /// state is read live; grants come from the registered manifest; every port is a `host` adapter.
    /// Egress here is unscoped (secret refs go out as given); use [`Plugins::scoped`].
    pub fn ctx<'a>(&'a self, id: &str, host: &'a Host) -> Result<Ctx<'a, SecretHandle>, CtxError> {
        let grants = self.grants(id, host)?;
        Ok(Ctx::new(grants, &self.store, host.ports()))
    }

    /// Like [`Plugins::ctx`], but egress swaps `lilith-secret-ref:<name>` headers for
    /// secrets granted to `id` (V2-07b). Call [`Scoped::ctx`] for the `Ctx`.
    pub fn scoped<'a>(&'a self, id: &str, host: &'a Host) -> Result<Scoped<'a>, CtxError> {
        let grants = self.grants(id, host)?;
        let m = self.manifest(id).ok_or_else(|| Error::Unknown(id.into()))?;
        let vault = Some(&host.secrets.0);
        let egress = SecretEgress::new(&host.egress, vault, &host.audit, m);
        Ok(Scoped {
            grants,
            store: &self.store,
            host,
            egress,
        })
    }

    fn grants(&self, id: &str, host: &Host) -> Result<Grants, CtxError> {
        let m = self.manifest(id).ok_or_else(|| Error::Unknown(id.into()))?;
        if !self.is_enabled(id)? && !self.is_enabling(id) {
            return Err(CtxError::Disabled(id.into()));
        }
        Grants::from_manifest(m).map_err(|d| CtxError::Denied(deny(host, id, d)))
    }
}

/// One plugin's grants plus its secret-ref egress port; lends out `Ctx` values.
#[allow(missing_debug_implementations)] // holds the vault
pub struct Scoped<'a> {
    grants: Grants,
    store: &'a Store,
    host: &'a Host,
    egress: SecretEgress<'a>,
}

impl Scoped<'_> {
    pub fn ctx(&self) -> Ctx<'_, SecretHandle> {
        let mut ports = self.host.ports();
        ports.egress = &self.egress;
        Ctx::new(self.grants.clone(), self.store, ports)
    }
}

/// Audit a grant-time denial the same way `Ctx` audits a call-time one.
fn deny(host: &Host, plugin: &str, denied: Denied) -> CapError {
    use lilith_sdk::caps::AuditSink;
    let target = match &denied {
        Denied::Forbidden(c) => format!("forbidden:{c}"),
        other => format!("grant:{other}"),
    };
    let actor = format!("plugin:{plugin}");
    let data = "{\"kind\":\"forbidden\"}";
    let plugin = plugin.to_string();
    match host.audit.append(&actor, DENIED_ACTION, &target, data) {
        Ok(()) => CapError::Denied { plugin, denied },
        Err(audit) => CapError::Unaudited {
            plugin,
            denied,
            audit,
        },
    }
}
