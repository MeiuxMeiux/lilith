//! Reads of a signed copy: who signed it, and its stored PDF (hash checked).

use crate::chain;
use crate::model::{Error, Result};
use crate::Waivers;

impl Waivers {
    /// Who signed `sig` and its stored copy key: `(signer, pdf_key, pdf_sha256)`.
    pub fn signature(&self, sig: &str) -> Result<(String, String, String)> {
        self.db
            .read(|c| {
                c.opt(
                    "SELECT signer_user, pdf_key, pdf_sha256 FROM waivers_signatures WHERE id = ?1",
                    [sig],
                )
            })?
            .ok_or(Error::Unknown)
    }

    /// The stored PDF bytes of a signed copy (checked against the recorded hash).
    pub fn pdf(&self, sig: &str) -> Result<Vec<u8>> {
        let (_, key, sha) = self.signature(sig)?;
        let key =
            lilith_storage::ObjectKey::parse(&key).map_err(|e| Error::Objects(e.to_string()))?;
        let bytes = self
            .objects
            .get(&key)
            .map_err(|e| Error::Objects(e.to_string()))?;
        if chain::sha(&bytes) != sha {
            return Err(Error::Objects("pdf hash mismatch".into()));
        }
        Ok(bytes)
    }
}
