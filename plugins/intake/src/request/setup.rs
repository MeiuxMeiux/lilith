//! Booking setup (BK-09), the store half: which preset the booking runs on, switched in
//! one tap to a listed alternative and undone the same way. Every move appends a row to
//! `intake_setup` (append-only); the current setup is the latest row, else the settings
//! `booking` object (`{preset, <rule>: ..}`, or `{preset, rules}`), else request-confirm. Undo appends the row
//! before the latest again, exactly, so the trail is never rewritten.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::engine::preset::{resolve_product, switch, Product, Resolved};
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

/// The fallback preset when nothing was chosen yet.
pub const DEFAULT_PRESET: &str = "request-confirm";
pub(super) const ROWS: &str = "SELECT json_object('seq', seq, 'kind', kind, 'preset', preset,
  'rules', rules, 'actor', actor, 'at_ms', at_ms) FROM intake_setup";

/// Runs inside the move's transaction with the new product file (the audit row).
pub type SetupAudit<'a> = dyn Fn(&Conn<'_>, &Product) -> lilith_store::Result<()> + 'a;

/// One row of the setup trail, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupStep {
    pub seq: i64,
    pub kind: String,
    pub preset: String,
    /// The preset's title (filled on read; the id if the preset is gone).
    #[serde(default)]
    pub title: String,
    pub actor: String,
    pub at_ms: i64,
    /// The rules overrides as stored (JSON text), kept off the wire.
    #[serde(skip_serializing)]
    pub(super) rules: String,
}

pub(super) type Row = SetupStep;

fn product(preset: &str, rules: &str) -> Product {
    Product {
        preset: preset.to_string(),
        rules: serde_json::from_str(rules).unwrap_or_default(),
    }
}

/// The settings `booking` object. Settings nest one level (the schema check and the panel),
/// so the rules sit beside `preset`; a nested `rules` table still reads.
fn saved_product(v: &serde_json::Value) -> Option<Product> {
    let mut rules = v.as_object()?.clone();
    if rules.contains_key("rules") {
        return serde_json::from_value(v.clone()).ok();
    }
    let preset = rules.remove("preset")?;
    serde_json::from_value(serde_json::json!({ "preset": preset, "rules": rules })).ok()
}

pub(super) fn invalid(e: impl ToString) -> IntakeError {
    IntakeError::Invalid(e.to_string())
}

pub(super) fn latest(t: &Conn<'_>, n: i64) -> lilith_store::Result<Vec<Row>> {
    let rows = t.all::<(String,)>(&format!("{ROWS} ORDER BY seq DESC LIMIT ?1"), [n])?;
    Ok(rows
        .iter()
        .filter_map(|(j,)| serde_json::from_str(j).ok())
        .collect())
}

impl Intake {
    /// The setup before any switch: the settings `booking` object if it resolves.
    fn base_setup(&self) -> Product {
        let saved = (self.settings)()
            .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
            .and_then(|v| saved_product(v.get("booking")?))
            .filter(|p| resolve_product(p).is_ok());
        saved.unwrap_or_else(|| Product {
            preset: DEFAULT_PRESET.into(),
            ..Product::default()
        })
    }

    pub(super) fn setup_in(&self, rows: &[Row]) -> Product {
        rows.first()
            .map(|r| product(&r.preset, &r.rules))
            .unwrap_or_else(|| self.base_setup())
    }

    /// The product file the booking runs on now.
    pub fn setup(&self) -> Result<Product> {
        let rows = self.store.read(|t| latest(t, 1))?;
        Ok(self.setup_in(&rows))
    }

    /// One tap: switch to the listed alternative `to`; carried rules survive.
    pub fn switch_setup(&self, to: &str, actor: &str, audit: &SetupAudit<'_>) -> Result<Resolved> {
        self.append_setup("switch", actor, audit, |me, rows| {
            switch(&me.setup_in(rows), to).map_err(invalid)
        })
    }

    /// Undo the latest move: the setup before it comes back as a new row.
    pub fn undo_setup(&self, actor: &str, audit: &SetupAudit<'_>) -> Result<Resolved> {
        self.append_setup("undo", actor, audit, |me, rows| match rows.len() {
            0 => Err(invalid("nothing to undo")),
            _ => Ok(me.setup_in(&rows[1..])),
        })
    }

    fn append_setup(
        &self,
        kind: &str,
        actor: &str,
        audit: &SetupAudit<'_>,
        next: impl FnOnce(&Self, &[Row]) -> Result<Product>,
    ) -> Result<Resolved> {
        if actor.trim().is_empty() {
            return Err(invalid("actor"));
        }
        let now = self.now();
        self.store.write(|t| {
            let rows = latest(t, 2)?;
            let p = match next(self, &rows).and_then(|p| {
                let r = resolve_product(&p).map_err(invalid)?;
                Ok((p, r))
            }) {
                Ok(v) => v,
                Err(e) => return Ok(Err(e)),
            };
            let rules = serde_json::to_string(&p.0.rules).unwrap_or_else(|_| "{}".into());
            t.execute(
                "INSERT INTO intake_setup (kind, preset, rules, actor, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (kind, &p.0.preset, &rules, actor, now),
            )?;
            audit(t, &p.0)?;
            Ok(Ok(p.1))
        })?
    }
}
