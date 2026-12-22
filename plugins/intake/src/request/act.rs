//! The owner's moves on a request, each one `BEGIN IMMEDIATE`: due holds expire first
//! (so a lapsed hold frees its date), then the legal move, then for hold and accept the
//! day cap and the overlap check (buffer included) unless the owner overrides; the shortest
//! booking has an override of its own. The
//! `intake_requests_no_overlap` trigger refuses a raw overlap again in the database.

use lilith_store::Conn;

use super::guard::Allow;
use super::model::{req_next, ReqAction, ReqStatus};
use super::tx;
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

const DAY_MS: i64 = 86_400_000;

/// One owner action: who, an optional note, the override and a hold length.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReqMove<'a> {
    pub actor: &'a str,
    pub note: &'a str,
    /// "Two gigs this day, I know": skip the day cap and the overlap guard.
    pub override_ok: bool,
    /// "Shorter than my minimum, I know": skip `requests.min_hours` only.
    pub override_short: bool,
    /// Hold length in days (`None` = the saved default).
    pub hold_days: Option<i64>,
    /// Hold length in minutes (BK-08, short holds such as 15 min); wins over days.
    pub hold_minutes: Option<i64>,
}

impl ReqMove<'_> {
    fn allow(&self) -> Allow {
        Allow {
            overlap: self.override_ok,
            short: self.override_short,
        }
    }
}

type Row = (String, i64, i64, String);

/// Runs inside the move's transaction after it applied (an error rolls it back).
pub type After<'a> = dyn Fn(&Conn<'_>, ReqStatus) -> lilith_store::Result<()> + 'a;

impl Intake {
    /// Apply `action` to request `id`. `Expire` is refused here (the job owns it).
    pub fn act_request(&self, id: &str, action: ReqAction, m: &ReqMove<'_>) -> Result<ReqStatus> {
        self.act_request_with(id, action, m, &|_, _| Ok(()))
    }

    /// [`Self::act_request`] plus `after` on the same write connection (the audit row).
    pub fn act_request_with(
        &self,
        id: &str,
        action: ReqAction,
        m: &ReqMove<'_>,
        after: &After<'_>,
    ) -> Result<ReqStatus> {
        if action == ReqAction::Expire {
            return Err(IntakeError::Invalid("expire is the hold job's".into()));
        }
        if m.note.chars().count() > 4000 || m.actor.trim().is_empty() {
            return Err(IntakeError::Invalid("note or actor".into()));
        }
        let r = self.req_rules();
        let now = self.now();
        let hold_days = m.hold_days.unwrap_or(r.hold_days);
        if !(1..=60).contains(&hold_days)
            || m.hold_minutes.is_some_and(|h| !(1..=86_400).contains(&h))
        {
            return Err(IntakeError::Invalid(
                "hold_days: 1..=60, hold_minutes: 1..=86400".into(),
            ));
        }
        let hold_ms = m.hold_minutes.map_or(hold_days * DAY_MS, |h| h * 60_000);
        self.store.write(|t| {
            tx::expire_due(t, now)?;
            let row = t.opt::<Row>(
                "SELECT status, start_ms, end_ms, day FROM intake_requests WHERE id = ?1",
                [id],
            )?;
            let Some((st, start, end, day)) = row else {
                return Ok(Err(IntakeError::Unknown(id.into())));
            };
            let from = ReqStatus::parse(&st).unwrap_or(ReqStatus::Spam);
            let to = match req_next(from, action) {
                Ok(to) => to,
                Err(e) => return Ok(Err(e)),
            };
            let takes = matches!(to, ReqStatus::Held | ReqStatus::Accepted);
            if takes && action != ReqAction::Note {
                if !m.override_ok && tx::on_day(t, now, &day, id)? >= r.per_day {
                    let max = u32::try_from(r.per_day).unwrap_or(1);
                    return Ok(Err(IntakeError::DayFull { date: day, max }));
                }
                if let Some(e) = self.guard(t, &r, now, (start, end), id, m.allow())? {
                    return Ok(Err(e));
                }
            }
            if action != ReqAction::Note {
                let until = if to == ReqStatus::Held {
                    now + hold_ms
                } else {
                    0
                };
                let ov = takes && m.override_ok;
                t.execute(
                    "UPDATE intake_requests SET status = ?2, hold_until_ms = ?3,
                     override_ok = ?4, updated_ms = ?5 WHERE id = ?1",
                    (id, to.as_str(), until, ov, now),
                )?;
            }
            let ov = takes && m.override_ok;
            tx::log(
                t,
                id,
                action.as_str(),
                Some(from),
                to,
                m.actor,
                m.note,
                ov,
                now,
            )?;
            after(t, to)?;
            Ok(Ok(to))
        })?
    }

    /// The hold expiry job: every hold past its time becomes expired; returns how many.
    /// The host runs it on a ticker; every write runs it first anyway.
    pub fn expire_holds(&self) -> Result<usize> {
        let now = self.now();
        Ok(self.store.write(|t| tx::expire_due(t, now))?)
    }
}
