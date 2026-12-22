//! Corrections (BK-06), undo and the trail: undo the latest change into a request while
//! its window is open (the new row is cancelled, the old row takes back its prior
//! status after the overlap check), recorded as one more `intake_changes` row.

use serde::{Deserialize, Serialize};

use super::change::Then;
use super::change_tx::take;
use super::guard::Allow;
use super::model::ReqStatus;
use super::tx;
use crate::engine::change::{undo_open, Line};
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

/// One row of the change trail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub seq: i64,
    pub kind: String,
    pub from_id: String,
    pub to_id: String,
    pub prior: String,
    pub lines: Vec<Line>,
    pub actor: String,
    pub note: String,
    pub undo_until_ms: i64,
    pub at_ms: i64,
}

const COLS: &str = "SELECT json_object('seq', seq, 'kind', kind, 'from_id', from_id,
  'to_id', to_id, 'prior', prior, 'lines', json(lines), 'actor', actor, 'note', note,
  'undo_until_ms', undo_until_ms, 'at_ms', at_ms) FROM intake_changes";

fn parse(rows: Vec<(String,)>) -> Vec<Change> {
    rows.iter()
        .filter_map(|(j,)| serde_json::from_str(j).ok())
        .collect()
}

impl Intake {
    /// Every change that touched `id` (as old or new row), oldest first.
    pub fn changes(&self, id: &str) -> Result<Vec<Change>> {
        let sql = format!("{COLS} WHERE from_id = ?1 OR to_id = ?1 ORDER BY seq");
        Ok(parse(self.store.read(|t| t.all::<(String,)>(&sql, [id]))?))
    }

    /// Undo the change that made `id`; returns the restored (old) request id.
    pub fn undo_change(&self, id: &str, actor: &str) -> Result<String> {
        self.undo_change_with(id, actor, &|_, _| Ok(()))
    }

    /// [`Intake::undo_change`] with `after(tx, restored_id)` in the same transaction.
    pub fn undo_change_with(&self, id: &str, actor: &str, after: &Then<'_>) -> Result<String> {
        if actor.trim().is_empty() {
            return Err(IntakeError::Invalid("actor".into()));
        }
        let r = self.req_rules();
        let now = self.now();
        self.store.write(|t| {
            tx::expire_due(t, now)?;
            let last = t.all::<(String,)>(
                &format!("{COLS} WHERE to_id = ?1 AND kind <> 'undo' ORDER BY seq DESC LIMIT 1"),
                [id],
            )?;
            let Some(c) = parse(last).pop() else {
                return Ok(Err(IntakeError::Invalid("no change to undo".into())));
            };
            let (later,) = t.one::<(i64,)>(
                "SELECT COUNT(*) FROM intake_changes WHERE seq > ?1
                 AND (from_id = ?2 OR to_id = ?2 OR from_id = ?3 OR to_id = ?3)",
                (c.seq, id, &c.from_id),
            )?;
            if later > 0 || !undo_open(now, c.undo_until_ms) {
                return Ok(Err(IntakeError::Invalid("undo window closed".into())));
            }
            let Some((st, until)) = t.opt::<(String, i64)>(
                "SELECT status, hold_until_ms FROM intake_requests WHERE id = ?1",
                [id],
            )?
            else {
                return Ok(Err(IntakeError::Unknown(id.into())));
            };
            let (start, end, old_until) = t.one::<(i64, i64, i64)>(
                "SELECT start_ms, end_ms, hold_until_ms FROM intake_requests WHERE id = ?1",
                [&c.from_id],
            )?;
            let prior = ReqStatus::parse(&c.prior).unwrap_or(ReqStatus::New);
            let cur = ReqStatus::parse(&st).unwrap_or(ReqStatus::New);
            let takes = matches!(prior, ReqStatus::Held | ReqStatus::Accepted);
            if takes {
                // Back to a length the owner had already taken: only the overlap is asked, and
                // always: an override of the change was a yes for the new dates, not these.
                let ok = Allow {
                    overlap: false,
                    short: true,
                };
                if let Some(e) = self.guard(t, &r, now, (start, end), id, ok)? {
                    return Ok(Err(e));
                }
            }
            take(t, id, "cancelled", until, false, now)?;
            tx::log(
                t,
                id,
                "undo",
                Some(cur),
                ReqStatus::Cancelled,
                actor,
                "",
                false,
                now,
            )?;
            take(t, &c.from_id, &c.prior, old_until, false, now)?;
            let back = ReqStatus::Cancelled;
            tx::log(
                t,
                &c.from_id,
                "undo",
                Some(back),
                prior,
                actor,
                "",
                false,
                now,
            )?;
            let back_lines: Vec<Line> = c
                .lines
                .iter()
                .map(|l| Line {
                    field: l.field.clone(),
                    from: l.to.clone(),
                    to: l.from.clone(),
                })
                .collect();
            let lines = serde_json::to_string(&back_lines).unwrap_or_default();
            t.execute(
                "INSERT INTO intake_changes (kind, from_id, to_id, prior, lines, actor, note,
                 undo_until_ms, at_ms) VALUES ('undo', ?1, ?2, ?3, ?4, ?5, '', 0, ?6)",
                (id, &c.from_id, &st, &lines, actor, now),
            )?;
            after(t, &c.from_id)?;
            Ok(Ok(c.from_id.clone()))
        })?
    }
}
