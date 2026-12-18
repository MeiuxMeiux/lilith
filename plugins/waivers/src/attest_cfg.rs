//! Per-document attestation settings (what the signing step asks for, e.g. a membership
//! id). Insert-only history; the newest row is the setting. Audited.

use lilith_store::params;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::docs::ev;
use crate::model::{slug, text, Error, Result, MAX_FIELD};
use crate::Waivers;

/// What the signing step asks a guardian to attest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestCfg {
    /// Attestation kind (a slug, e.g. `membership-id`).
    pub kind: String,
    /// The field label; empty = a yes switch with no field.
    #[serde(default)]
    pub field_label: String,
    #[serde(default)]
    pub help: String,
    #[serde(default = "yes")]
    pub required: bool,
}

fn yes() -> bool {
    true
}

fn opt_text(s: &str, word: &'static str) -> Result<String> {
    if s.trim().is_empty() {
        return Ok(String::new());
    }
    text(s, MAX_FIELD * 2, word)
}

impl Waivers {
    /// The attestation setting of document `s` (slug), if one was ever set.
    pub fn attest_cfg(&self, s: &str) -> Result<Option<AttestCfg>> {
        let row: Option<(String, String, String, bool)> = self.db.read(|c| {
            c.opt(
                "SELECT a.kind, a.field_label, a.help, a.required FROM waivers_attest_cfg a
                 JOIN waivers_docs d ON d.id = a.doc WHERE d.slug = ?1 ORDER BY a.seq DESC LIMIT 1",
                [s],
            )
        })?;
        Ok(row.map(|(kind, field_label, help, required)| AttestCfg {
            kind,
            field_label,
            help,
            required,
        }))
    }

    /// Set the attestation of document `s` (slug); signed rows are untouched.
    pub fn set_attest_cfg(&self, by: &str, s: &str, a: &AttestCfg) -> Result<()> {
        let kind = slug(&a.kind)?.to_string();
        let label = opt_text(&a.field_label, "bad_label")?;
        let help = opt_text(&a.help, "bad_help")?;
        let now = self.now();
        self.db.write_audited(|c| {
            let doc: Option<(String,)> = c.opt("SELECT id FROM waivers_docs WHERE slug = ?1", [s])?;
            let Some((doc,)) = doc else { return Ok((Err(Error::Unknown), None)) };
            c.execute(
                "INSERT INTO waivers_attest_cfg (doc, kind, field_label, help, required, by_user, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![doc, kind, label, help, a.required, by, now],
            )?;
            let data = json!({ "kind": kind, "required": a.required }).to_string();
            Ok((Ok(()), Some(ev(by, "waivers.attest_cfg", s, data))))
        })?
    }
}
