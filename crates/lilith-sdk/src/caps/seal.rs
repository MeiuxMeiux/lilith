//! [`Seal`]: one granted sealing purpose (card M8-04b). [`Ctx::seal`] checks the
//! `seal:<purpose>` capability (a denial is audited like any other), then hands back a
//! handle bound to this plugin's id and that purpose. The plugin cannot name another
//! plugin or purpose through it, and never holds a key: the host's [`SealPort`] derives
//! keys inside the vault.

use crate::caps::{CapError, Ctx, Denied, SealPort};

/// Capability prefix that grants a sealing purpose.
pub const SEAL_PREFIX: &str = "seal:";

/// Seal/open/MAC for one plugin + purpose. `Send + Sync`; holds no key and no `Ctx`.
pub struct Seal<'a> {
    port: &'a dyn SealPort,
    plugin: String,
    purpose: String,
}

impl Seal<'_> {
    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    /// Encrypt with a fresh nonce; the blob carries its key version.
    pub fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, CapError> {
        let r = self.port.seal(&self.plugin, &self.purpose, plain);
        r.map_err(CapError::Backend)
    }

    /// Decrypt a blob sealed for this plugin + purpose; anything else is an error.
    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, CapError> {
        let r = self.port.open(&self.plugin, &self.purpose, sealed);
        r.map_err(CapError::Backend)
    }

    /// Keyed 32-byte MAC, stable for this vault; `domain` separates uses.
    pub fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], CapError> {
        let r = self.port.mac(&self.plugin, &self.purpose, domain, data);
        r.map_err(CapError::Backend)
    }
}

impl std::fmt::Debug for Seal<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seal")
            .field("plugin", &self.plugin)
            .field("purpose", &self.purpose)
            .finish_non_exhaustive()
    }
}

impl<'a, H> Ctx<'a, H> {
    /// The sealing handle for a declared `seal:<purpose>`; ungranted = audited denial.
    pub fn seal(&self, purpose: &str) -> Result<Seal<'a>, CapError> {
        let cap = format!("{SEAL_PREFIX}{purpose}");
        if !self.grants.capabilities.contains(&cap) {
            return Err(self.deny(Denied::Seal(purpose.to_string())));
        }
        let port = self.ports.secrets.seals();
        let port = port.ok_or_else(|| CapError::Backend("no seal port on this host".into()))?;
        Ok(Seal {
            port,
            plugin: self.grants.plugin.clone(),
            purpose: purpose.to_string(),
        })
    }
}
