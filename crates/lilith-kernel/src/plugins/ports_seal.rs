//! The vault behind the sdk `SealPort` (card M8-04b). `Ctx::seal` has already checked
//! the plugin's `seal:<purpose>` grant and passes the plugin id from its grants; the
//! vault derives the key per plugin + purpose (HKDF over a data key, never exported).
//! Errors are the vault's typed messages: no key bytes, no plaintext, no host path.

use lilith_sdk::caps::SealPort;

use super::VaultSecrets;

impl SealPort for VaultSecrets {
    fn seal(&self, plugin: &str, purpose: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.0
            .seal_for(plugin, purpose, plain)
            .map_err(|e| e.to_string())
    }

    /// Moves the plaintext out of the vault's zeroizing buffer (no stray copy is left).
    fn open(&self, plugin: &str, purpose: &str, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let mut pt = self
            .0
            .open_for(plugin, purpose, sealed)
            .map_err(|e| e.to_string())?;
        Ok(std::mem::take(&mut *pt))
    }

    fn mac(
        &self,
        plugin: &str,
        purpose: &str,
        domain: &str,
        data: &[u8],
    ) -> Result<[u8; 32], String> {
        self.0
            .mac_for(plugin, purpose, domain, data)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
#[path = "tests_seal.rs"]
mod tests;
