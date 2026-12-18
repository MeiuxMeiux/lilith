//! Booking setup (BK-09), the read the admin panel shows: the sentence now, the venue
//! zone, the one-tap alternatives as they would read for this product, and the trail.

use serde::Serialize;

use super::setup::{invalid, latest, SetupStep};
use crate::engine::preset::{alternatives, find, resolve_product, Choice, Resolved};
use crate::error::Result;
use crate::intake::Intake;

const HISTORY: i64 = 20;

/// What the admin panel shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetupView {
    pub current: Resolved,
    /// The venue's zone: the preset's `zone` rule, else the owner tz.
    pub zone: String,
    pub alternatives: Vec<Choice>,
    /// Newest first, at most 20.
    pub history: Vec<SetupStep>,
    pub can_undo: bool,
}

impl Intake {
    /// The panel's view of the booking setup.
    pub fn setup_view(&self) -> Result<SetupView> {
        let mut history = self.store.read(|t| latest(t, HISTORY))?;
        let cur = self.setup_in(&history);
        let current = resolve_product(&cur).map_err(invalid)?;
        for h in &mut history {
            h.title = find(&h.preset).map_or_else(|_| h.preset.clone(), |p| p.title);
        }
        let zone = current.rules.zone.clone();
        Ok(SetupView {
            zone: zone.unwrap_or_else(|| self.req_rules().tz),
            alternatives: alternatives(&cur).map_err(invalid)?,
            can_undo: !history.is_empty(),
            history,
            current,
        })
    }
}
