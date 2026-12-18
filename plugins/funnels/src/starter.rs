//! Funnel starters (F8-08): data files in `templates/funnels/*.toml`, compiled in. A
//! starter makes a funnel with its steps, each with one draft variant "A" holding the
//! starter's words. Nothing goes live until the owner says so.

use serde::Deserialize;

use crate::book::Book;
use crate::copy::Copy;
use crate::error::{invalid, Result};
use crate::model::StepKind;

/// (name, file text) of every starter, in the order the panel shows them.
pub const STARTERS: &[(&str, &str)] = &[
    (
        "waitlist",
        include_str!("../../../templates/funnels/waitlist.toml"),
    ),
    (
        "download",
        include_str!("../../../templates/funnels/download.toml"),
    ),
    (
        "newsletter",
        include_str!("../../../templates/funnels/newsletter.toml"),
    ),
    (
        "launch",
        include_str!("../../../templates/funnels/launch.toml"),
    ),
];

/// One parsed starter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Starter {
    pub title: String,
    pub steps: Vec<StarterStep>,
}

/// One step of a starter and its first variant's words.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterStep {
    pub kind: String,
    pub headline: String,
    pub text: String,
    pub button: String,
    #[serde(default)]
    pub consent: String,
}

/// Parse the starter called `name`.
pub fn starter(name: &str) -> Result<Starter> {
    let Some((_, src)) = STARTERS.iter().find(|s| s.0 == name) else {
        return invalid("starter");
    };
    toml::from_str(src).or_else(|_| invalid("starter"))
}

impl Book {
    /// Make funnel `slug` from starter `name`; `title` overrides the starter's when set.
    pub fn from_starter(&self, actor: &str, name: &str, slug: &str, title: &str) -> Result<String> {
        let s = starter(name)?;
        let kinds: Vec<StepKind> = s
            .steps
            .iter()
            .filter_map(|t| StepKind::parse(&t.kind))
            .collect();
        if kinds.len() != s.steps.len() {
            return invalid("starter");
        }
        let title = if title.trim().is_empty() {
            &s.title
        } else {
            title
        };
        let id = self.create_funnel(actor, slug, title)?;
        for (t, kind) in s.steps.iter().zip(kinds) {
            let step = self.add_step(actor, &id, kind)?;
            let v = self.add_variant(actor, &step, "A", 100)?;
            let copy = Copy {
                headline: t.headline.clone(),
                text: t.text.clone(),
                button: t.button.clone(),
                consent: t.consent.clone(),
            };
            self.set_copy(actor, &v, &copy)?;
        }
        Ok(id)
    }
}
