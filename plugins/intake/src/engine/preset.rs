//! Presets (BK-02): a client's booking is configured ahead from a preset archetype plus a
//! small product file (`preset = "charter-hourly"` + `[rules]` overrides). Each preset
//! names 2-4 alternatives the admin can switch to in one tap ("Other ways to set this up").

use serde::{Deserialize, Serialize};

use super::mode::{Deposit, Mode};
use super::rules::Rules;
use super::{zone, EngineError, Result};

const SRC: [&str; 7] = [
    include_str!("../../presets/request-confirm.toml"),
    include_str!("../../presets/seat-runs.toml"),
    include_str!("../../presets/charter-hourly.toml"),
    include_str!("../../presets/appointment-slots.toml"),
    include_str!("../../presets/rental-days.toml"),
    include_str!("../../presets/recurring-class.toml"),
    include_str!("../../presets/group-party.toml"),
];

/// One way to switch: the target preset and why someone would.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alt {
    pub preset: String,
    pub why: String,
}

/// A preset archetype (plugins/intake/presets/*.toml).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub mode: Mode,
    pub title: String,
    /// One plain sentence; `{key}` placeholders read from the rules.
    pub sentence: String,
    #[serde(default)]
    pub rules: Rules,
    pub alternatives: Vec<Alt>,
}

/// A product's own booking file: which preset, and what differs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Product {
    pub preset: String,
    #[serde(default)]
    pub rules: Rules,
}

/// A preset with the product's overrides applied, ready to serve and to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolved {
    pub id: String,
    pub mode: Mode,
    pub title: String,
    pub sentence: String,
    pub rules: Rules,
}

/// One "Other ways to set this up" row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub sentence: String,
    pub why: String,
}

fn bad(s: String) -> EngineError {
    EngineError::Invalid(s)
}

/// Every compiled-in preset, parsed and checked.
pub fn library() -> Result<Vec<Preset>> {
    let all: Vec<Preset> = SRC
        .iter()
        .map(|s| toml::from_str(s).map_err(|e| bad(format!("preset: {e}"))))
        .collect::<Result<_>>()?;
    for p in &all {
        check(p, &all)?;
    }
    Ok(all)
}

/// The preset `id`.
pub fn find(id: &str) -> Result<Preset> {
    library()?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| bad(format!("no preset {id}")))
}

/// Rules a mode needs are set; numbers make sense; the zone exists.
pub fn check_rules(mode: Mode, r: &Rules) -> Result<()> {
    if let Some(k) = mode.needs().iter().find(|k| r.raw(k).is_none()) {
        return Err(bad(format!("{mode:?} needs {k}")));
    }
    if r.gratuity_bp.unwrap_or(0) > 10_000 || r.deposit_bp.unwrap_or(0) > 10_000 {
        return Err(bad("a share is at most 100%".into()));
    }
    if r.deposit.unwrap_or_default() != Deposit::Off && r.deposit_bp.unwrap_or(0) == 0 {
        return Err(bad("deposit on needs deposit_bp".into()));
    }
    if r.min_party.unwrap_or(0) > r.max_party.unwrap_or(u32::MAX) {
        return Err(bad("min_party above max_party".into()));
    }
    if let Some(z) = &r.zone {
        zone::zone(z)?;
    }
    Ok(())
}

fn check(p: &Preset, all: &[Preset]) -> Result<()> {
    check_rules(p.mode, &p.rules)?;
    render(&p.sentence, &p.rules)?;
    if !(2..=4).contains(&p.alternatives.len()) {
        return Err(bad(format!("{}: 2-4 alternatives", p.id)));
    }
    for a in &p.alternatives {
        if a.preset == p.id || !all.iter().any(|q| q.id == a.preset) {
            return Err(bad(format!("{}: bad alternative {}", p.id, a.preset)));
        }
    }
    Ok(())
}

mod apply;
pub use apply::{alternatives, render, resolve, resolve_product, switch};
