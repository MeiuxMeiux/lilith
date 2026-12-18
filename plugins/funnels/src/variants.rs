//! Each step's weighted variants: add as draft, put live, list.

use crate::book::{event, new_id, Book};
use crate::error::{invalid, Error, Result};
use crate::model::{Variant, VariantState};

impl Book {
    /// A new draft variant; `weight` is 0..=1000.
    pub fn add_variant(&self, actor: &str, step: &str, label: &str, weight: i64) -> Result<String> {
        if !(0..=1000).contains(&weight) || label.trim().is_empty() || label.len() > 80 {
            return invalid("label or weight");
        }
        let id = new_id()?;
        self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO funnels_variants (id, step_id, label, weight) VALUES (?1, ?2, ?3, ?4)",
                (&id, step, label.trim(), weight),
            )?;
            Ok(((), event(actor, "funnels.variant", &id)))
        })?;
        Ok(id)
    }

    /// Put a variant live or back to draft.
    pub fn set_state(&self, actor: &str, variant: &str, state: VariantState) -> Result<()> {
        let n = self.store.write_audited(|c| {
            let n = c.execute(
                "UPDATE funnels_variants SET state = ?2 WHERE id = ?1",
                (variant, state.as_str()),
            )?;
            Ok((
                n,
                (n > 0)
                    .then(|| event(actor, "funnels.state", variant))
                    .flatten(),
            ))
        })?;
        if n == 0 {
            Err(Error::NotFound)
        } else {
            Ok(())
        }
    }

    /// A step's variants, oldest first.
    pub fn variants(&self, step: &str) -> Result<Vec<Variant>> {
        let q = "SELECT id, label, weight, state FROM funnels_variants WHERE step_id = ?1 ORDER BY rowid";
        let rows = self
            .store
            .read(|c| c.all::<(String, String, i64, String)>(q, [step]))?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, label, weight, s)| {
                let state = VariantState::parse(&s)?;
                Some(Variant {
                    id,
                    label,
                    weight,
                    state,
                })
            })
            .collect())
    }
}
