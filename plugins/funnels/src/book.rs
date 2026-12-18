//! Funnels, their ordered steps and weighted variants over the walled `funnels_` store.
//! Edits are audited; the order rule (kinds never go backwards) holds inside the write.

use std::sync::Arc;

use lilith_store::{AuditEvent, PluginStore};

use crate::error::{invalid, Error, Result};
use crate::model::{Step, StepKind};
use crate::ports::Sealer;

/// Clock in ms since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The funnel engine's store, seal and clock.
#[derive(Clone)]
pub struct Book {
    pub(crate) store: PluginStore,
    pub(crate) sealer: Arc<dyn Sealer>,
    pub(crate) now: Clock,
}

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Book")
    }
}

pub(crate) fn event(actor: &str, action: &str, target: &str) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: "{}".into(),
    })
}

pub(crate) fn new_id() -> Result<String> {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).map_err(|e| Error::Seal(format!("random: {e}")))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn slug_ok(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Book {
    pub fn new(store: PluginStore, sealer: Arc<dyn Sealer>, now: Clock) -> Self {
        Self { store, sealer, now }
    }

    /// A new funnel; `slug` is lowercase letters, digits and dashes.
    pub fn create_funnel(&self, actor: &str, slug: &str, title: &str) -> Result<String> {
        if !slug_ok(slug) || title.trim().is_empty() || title.len() > 120 {
            return invalid("slug or title");
        }
        if self.funnel_id(slug)?.is_some() {
            return Err(Error::Duplicate);
        }
        let (id, at) = (new_id()?, (self.now)());
        self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO funnels_funnels (id, slug, title, created_at) VALUES (?1, ?2, ?3, ?4)",
                (&id, slug, title.trim(), at),
            )?;
            Ok((id.clone(), event(actor, "funnels.create", &id)))
        })?;
        Ok(id)
    }

    pub fn funnel_id(&self, slug: &str) -> Result<Option<String>> {
        let q = "SELECT id FROM funnels_funnels WHERE slug = ?1";
        Ok(self
            .store
            .read(|c| c.opt::<(String,)>(q, [slug]))?
            .map(|r| r.0))
    }

    /// Append a step. Its kind must come after the last step's kind.
    pub fn add_step(&self, actor: &str, funnel: &str, kind: StepKind) -> Result<String> {
        let id = new_id()?;
        self.store.write_audited(|c| {
            let q = "SELECT pos, kind FROM funnels_steps WHERE funnel_id = ?1 ORDER BY pos DESC";
            let last = c.opt::<(i64, String)>(q, [funnel])?;
            let pos = match last {
                Some((_, k)) if StepKind::parse(&k).is_none_or(|k| k >= kind) => {
                    return Ok((Err(Error::Invalid("step order".into())), None));
                }
                Some((p, _)) => p + 1,
                None => 0,
            };
            c.execute(
                "INSERT INTO funnels_steps (id, funnel_id, pos, kind) VALUES (?1, ?2, ?3, ?4)",
                (&id, funnel, pos, kind.as_str()),
            )?;
            Ok((Ok(id.clone()), event(actor, "funnels.step", &id)))
        })?
    }

    /// A funnel's steps in order.
    pub fn steps(&self, funnel: &str) -> Result<Vec<Step>> {
        let q = "SELECT id, pos, kind FROM funnels_steps WHERE funnel_id = ?1 ORDER BY pos";
        let rows = self
            .store
            .read(|c| c.all::<(String, i64, String)>(q, [funnel]))?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, pos, k)| {
                Some(Step {
                    id,
                    pos,
                    kind: StepKind::parse(&k)?,
                })
            })
            .collect())
    }
}
