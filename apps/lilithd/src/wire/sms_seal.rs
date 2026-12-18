//! The SMS number sealer (W5-11c): the plugin's granted `seal:numbers` handle, opened
//! from a fresh plugin ctx per call (so the late-bound host is read at call time). Keys
//! are derived inside the vault per plugin + purpose; the plugin sees only ciphertext,
//! the keyed index and its own plaintext. Unattached, disabled or ungranted = an error
//! (every number operation then refuses), never a fallback key.

use lilith_plugin_sms::seal::PURPOSE;
use lilith_plugin_sms::Sealer;
use lilith_sdk::caps::{CapError, Seal};

use super::{Wiring, ID};

/// [`Sealer`] over the vault's seal port for plugin `sms`, purpose [`PURPOSE`].
#[derive(Debug, Clone)]
pub struct VaultNumbers(pub Wiring);

impl VaultNumbers {
    fn with<T>(&self, f: impl FnOnce(&Seal<'_>) -> Result<T, CapError>) -> Result<T, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(PURPOSE).map_err(|e| e.to_string())?;
        f(&seal).map_err(|e| e.to_string())
    }
}

impl Sealer for VaultNumbers {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.seal(plain))
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.open(sealed))
    }
    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String> {
        self.with(|s| s.mac(domain, data))
    }
}
