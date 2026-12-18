//! The gate API: is a dependent covered by a document at an instant?

use lilith_store::params;

use crate::docs::version;
use crate::model::{Error, Result, Signed};
use crate::Waivers;

const LIVE: &str = "SELECT s.id, s.n, s.signed_ms, s.expires_ms FROM waivers_signatures s
    JOIN waivers_docs d ON d.id = s.doc
    WHERE d.slug = ?1 AND s.dependent_id = ?2 AND s.signed_ms <= ?3 AND s.expires_ms > ?3
      AND NOT EXISTS (SELECT 1 FROM waivers_revocations r WHERE r.signature = s.id AND r.at_ms <= ?3)
    ORDER BY s.signed_ms DESC";

impl Waivers {
    /// The signature that covers `dependent` for document `doc` (slug) at `at`, if any:
    /// signed by then, not expired, not revoked by then, and (when the document's
    /// `require_latest` is on) on the newest version published by `at`.
    pub fn valid_for(&self, dependent: &str, doc: &str, at: i64) -> Result<Option<Signed>> {
        self.db.read(|c| {
            let latest: Option<(bool,)> = c.opt(
                "SELECT require_latest FROM waivers_docs WHERE slug = ?1",
                [doc],
            )?;
            let Some((latest,)) = latest else {
                return Ok(Err(Error::Unknown));
            };
            let newest = match version(c, doc, None, at) {
                Ok(v) => v.n,
                Err(Error::Unknown) => return Ok(Ok(None)),
                Err(e) => return Ok(Err(e)),
            };
            let rows: Vec<(String, i64, i64, i64)> = c.all(LIVE, params![doc, dependent, at])?;
            let hit = rows.into_iter().find(|r| !latest || r.1 == newest);
            let Some((id, n, signed_ms, expires_ms)) = hit else {
                return Ok(Ok(None));
            };
            let (pdf_key, pdf_sha256): (String, String) = c.one(
                "SELECT pdf_key, pdf_sha256 FROM waivers_signatures WHERE id = ?1",
                [&id],
            )?;
            Ok(Ok(Some(Signed {
                id,
                n,
                signed_ms,
                expires_ms,
                pdf_key,
                pdf_sha256,
            })))
        })?
    }

    /// Does the evidence chain verify? `Ok(None)` = intact, else the first broken seq.
    pub fn verify_chain(&self) -> Result<Option<i64>> {
        Ok(self.db.read(crate::chain::verify)?)
    }
}
