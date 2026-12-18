//! Attestations: a member states a field for a dependent (e.g. a membership id); staff
//! verify it once. Both are insert-only and chained; verify is audited.

use lilith_store::{params, Ulid};
use serde_json::json;

use crate::chain;
use crate::docs::ev;
use crate::model::{slug, text, Error, Result, MAX_FIELD};
use crate::Waivers;

/// One attestation as the gate sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attestation {
    pub id: String,
    pub field_value: String,
    pub at_ms: i64,
    pub verified: bool,
}

impl Waivers {
    /// Record `kind = value` for `dependent`, stated by member `by`.
    pub fn attest(&self, by: &str, dependent: &str, kind: &str, value: &str) -> Result<String> {
        let (kind, dep) = (slug(kind)?, text(dependent, MAX_FIELD, "bad_dependent")?);
        let value = text(value, MAX_FIELD, "bad_value")?;
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write(|c| {
            c.execute(
                "INSERT INTO waivers_attestations (id, dependent_id, kind, field_value, attested_by, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, dep, kind, value, by, now],
            )?;
            chain::append(c, "attest", &id, now)
        })?;
        Ok(id)
    }

    /// Staff mark an attestation verified (once).
    pub fn verify(&self, by: &str, attestation: &str) -> Result<()> {
        let now = self.now();
        self.db.write_audited(|c| {
            let known: Option<(String,)> =
                c.opt("SELECT kind FROM waivers_attestations WHERE id = ?1", [attestation])?;
            let Some((kind,)) = known else { return Ok((Err(Error::Unknown), None)) };
            let done: Option<(String,)> =
                c.opt("SELECT attestation FROM waivers_verifications WHERE attestation = ?1", [attestation])?;
            if done.is_some() {
                return Ok((Err(Error::Exists), None));
            }
            c.execute(
                "INSERT INTO waivers_verifications (attestation, verified_by, at_ms) VALUES (?1, ?2, ?3)",
                params![attestation, by, now],
            )?;
            chain::append(c, "verify", attestation, now)?;
            let data = json!({ "kind": kind }).to_string();
            Ok((Ok(()), Some(ev(by, "waivers.verify", attestation, data))))
        })?
    }

    /// The newest attestation of `kind` for `dependent`, with its verify state.
    pub fn attestation(&self, dependent: &str, kind: &str) -> Result<Option<Attestation>> {
        let row: Option<(String, String, i64, i64)> = self.db.read(|c| {
            c.opt(
                "SELECT a.id, a.field_value, a.at_ms,
                   EXISTS (SELECT 1 FROM waivers_verifications v WHERE v.attestation = a.id)
                 FROM waivers_attestations a WHERE a.dependent_id = ?1 AND a.kind = ?2
                 ORDER BY a.at_ms DESC, a.id DESC LIMIT 1",
                params![dependent, kind],
            )
        })?;
        Ok(row.map(|(id, field_value, at_ms, v)| Attestation {
            id,
            field_value,
            at_ms,
            verified: v != 0,
        }))
    }
}
