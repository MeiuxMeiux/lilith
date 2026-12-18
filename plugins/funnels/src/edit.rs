//! Panel edits (F8-08) over the engine: list funnels, duplicate a variant as the next
//! letter, and put a whole funnel live or back to draft. Every write is audited.

use crate::book::{event, new_id, Book};
use crate::error::{Error, Result};
use crate::model::VariantState;

/// One funnel row for the panel list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub slug: String,
    pub title: String,
    /// Live variants across the funnel (0 = not live).
    pub live: i64,
}

impl Book {
    /// Every funnel, newest first.
    pub fn funnels(&self) -> Result<Vec<Summary>> {
        let q = "SELECT f.id, f.slug, f.title, (SELECT COUNT(*) FROM funnels_variants v \
                 JOIN funnels_steps s ON s.id = v.step_id \
                 WHERE s.funnel_id = f.id AND v.state = 'live') \
                 FROM funnels_funnels f ORDER BY f.created_at DESC, f.rowid DESC";
        let rows = self
            .store
            .read(|c| c.all::<(String, String, String, i64)>(q, []))?;
        Ok(rows
            .into_iter()
            .map(|(id, slug, title, live)| Summary {
                id,
                slug,
                title,
                live,
            })
            .collect())
    }

    /// A draft copy of `variant` on the same step, labelled with the next free letter.
    pub fn duplicate(&self, actor: &str, variant: &str) -> Result<String> {
        let id = new_id()?;
        self.store.write_audited(|c| {
            let q = "SELECT step_id, weight, body FROM funnels_variants WHERE id = ?1";
            let Some((step, weight, body)) = c.opt::<(String, i64, String)>(q, [variant])? else {
                return Ok((Err(Error::NotFound), None));
            };
            let q = "SELECT label FROM funnels_variants WHERE step_id = ?1";
            let used: Vec<(String,)> = c.all(q, [&step])?;
            let label = (b'A'..=b'Z')
                .map(|b| char::from(b).to_string())
                .find(|l| used.iter().all(|u| &u.0 != l))
                .unwrap_or_else(|| format!("V{}", used.len() + 1));
            c.execute(
                "INSERT INTO funnels_variants (id, step_id, label, weight, body) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (&id, &step, &label, weight, &body),
            )?;
            Ok((Ok(id.clone()), event(actor, "funnels.duplicate", &id)))
        })?
    }

    /// Put every variant of `funnel` live (or back to draft); returns how many changed.
    pub fn go_live(&self, actor: &str, funnel: &str, state: VariantState) -> Result<usize> {
        self.store
            .write_audited(|c| {
                let n = c.execute(
                    "UPDATE funnels_variants SET state = ?2 WHERE state != ?2 AND step_id IN \
                 (SELECT id FROM funnels_steps WHERE funnel_id = ?1)",
                    (funnel, state.as_str()),
                )?;
                Ok((n, event(actor, "funnels.go_live", funnel)))
            })
            .map_err(Error::from)
    }
}
