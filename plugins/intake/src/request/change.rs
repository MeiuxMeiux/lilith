//! Corrections (BK-06): reschedule or edit a live request by superseding it, in one
//! `BEGIN IMMEDIATE`: the old row is cancelled (so a small move never clashes with
//! itself), a new row takes the old status after the live rules and the overlap check
//! (the database trigger checks again), and `intake_changes` records both ids, the
//! changed lines and the undo deadline. Nothing is overwritten; the trail is the data.

use lilith_store::Ulid;
use serde_json::Value;

use super::model::ReqStatus;
use super::tx;
use crate::engine::change::{diff, kind};
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

pub use super::change_tx::Correction;
use super::change_tx::{snap, take};

type Who = (String, String, String, String);
/// Runs in the change's transaction with the resulting id (an error rolls it back).
pub type Then<'a> = dyn Fn(&lilith_store::Conn<'_>, &str) -> lilith_store::Result<()> + 'a;
type Span = (i64, i64, i64, String);

impl Intake {
    /// Reschedule or edit request `id`; returns the new request id.
    pub fn correct(&self, id: &str, c: &Correction<'_>) -> Result<String> {
        self.correct_with(id, c, &|_, _| Ok(()))
    }

    /// [`Intake::correct`] with `after(tx, new_id)` in the same transaction (the audit row).
    pub fn correct_with(&self, id: &str, c: &Correction<'_>, after: &Then<'_>) -> Result<String> {
        if c.actor.trim().is_empty() || !(0..=1440).contains(&c.undo_minutes) {
            return Err(IntakeError::Invalid("actor or undo_minutes".into()));
        }
        let r = self.req_rules();
        let now = self.now();
        let new_id = Ulid::new().to_string();
        self.store.write(|t| {
            tx::expire_due(t, now)?;
            let q = "SELECT email, name, details, status FROM intake_requests WHERE id = ?1";
            let Some((email, name, det, st)) = t.opt::<Who>(q, [id])? else {
                return Ok(Err(IntakeError::Unknown(id.into())));
            };
            let (flagged, start, end, tz) = t.one::<Span>(
                "SELECT flagged, start_ms, end_ms, tz FROM intake_requests WHERE id = ?1",
                [id],
            )?;
            let (until,) = t.one::<(i64,)>(
                "SELECT hold_until_ms FROM intake_requests WHERE id = ?1",
                [id],
            )?;
            if !matches!(st.as_str(), "new" | "held" | "accepted") {
                return Ok(Err(IntakeError::Invalid(format!(
                    "a {st} request cannot change"
                ))));
            }
            let (s2, e2) = (c.start_ms.unwrap_or(start), c.end_ms.unwrap_or(end));
            let det2 = c
                .details
                .clone()
                .map_or(det.clone(), |m| Value::Object(m).to_string());
            let lines = diff(&snap(&det, start, end, &tz), &snap(&det2, s2, e2, &tz));
            if lines.is_empty() {
                return Ok(Err(IntakeError::Invalid("nothing changed".into())));
            }
            let day = match (c.override_ok, r.check(now, s2, e2)) {
                (_, Ok(d)) => d,
                (true, Err(_)) => match r.day_of(s2) {
                    Ok(d) => d.to_string(),
                    Err(e) => return Ok(Err(e)),
                },
                (false, Err(e)) => return Ok(Err(e)),
            };
            let from = ReqStatus::parse(&st).unwrap_or(ReqStatus::New);
            // Every check before the first write: an early return must leave no trace.
            if from != ReqStatus::New && !c.override_ok {
                if tx::on_day(t, now, &day, id)? >= r.per_day {
                    let max = u32::try_from(r.per_day).unwrap_or(1);
                    return Ok(Err(IntakeError::DayFull { date: day, max }));
                }
                if tx::clash(t, now, (s2, e2), r.buffer_ms, id)? {
                    return Ok(Err(IntakeError::Taken));
                }
            }
            let k = kind(&lines);
            take(t, id, "cancelled", until, false, now)?;
            tx::log(
                t,
                id,
                k,
                Some(from),
                ReqStatus::Cancelled,
                c.actor,
                c.note,
                false,
                now,
            )?;
            t.execute(
                "INSERT INTO intake_requests (id, email, name, details, source, flagged,
                 start_ms, end_ms, day, tz, status, created_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'new', ?11, ?11)",
                (
                    &new_id,
                    &email,
                    &name,
                    &det2,
                    format!("change:{id}"),
                    flagged != 0,
                    s2,
                    e2,
                    &day,
                    &tz,
                    now,
                ),
            )?;
            if from != ReqStatus::New {
                take(t, &new_id, &st, until, c.override_ok, now)?;
            }
            tx::log(
                t,
                &new_id,
                k,
                None,
                from,
                c.actor,
                c.note,
                c.override_ok,
                now,
            )?;
            let lj = serde_json::to_string(&lines).unwrap_or_default();
            t.execute(
                "INSERT INTO intake_changes (kind, from_id, to_id, prior, lines, actor, note,
                 undo_until_ms, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (
                    k,
                    id,
                    &new_id,
                    &st,
                    &lj,
                    c.actor,
                    c.note,
                    now + c.undo_minutes * 60_000,
                    now,
                ),
            )?;
            after(t, &new_id)?;
            Ok(Ok(new_id.clone()))
        })?
    }
}
