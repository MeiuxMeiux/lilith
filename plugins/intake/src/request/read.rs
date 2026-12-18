//! Reads: one request, a status inbox, a request's log, the outbox feed after a seq, and
//! the public day grid (open, or why not; never who asked).

use jiff::civil::Date;
use serde::de::DeserializeOwned;

use super::model::{ReqEvent, Request};
use super::tx::LIVE;
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

pub(crate) const ROW: &str = "SELECT json_object('id', id, 'email', email, 'name', name,
  'details', json(details), 'source', source, 'flagged', json(iif(flagged, 'true', 'false')),
  'start_ms', start_ms, 'end_ms', end_ms, 'day', day, 'tz', tz, 'status', status,
  'hold_until_ms', hold_until_ms, 'override_ok', json(iif(override_ok, 'true', 'false')),
  'created_ms', created_ms) FROM intake_requests";

const EVENT: &str = "SELECT json_object('seq', seq, 'request_id', request_id,
  'action', action, 'from', from_s, 'to', to_s, 'actor', actor, 'note', note,
  'override_ok', json(iif(override_ok, 'true', 'false')), 'at_ms', at_ms)
  FROM intake_request_log";

pub(crate) fn parse<T: DeserializeOwned>(rows: Vec<(String,)>) -> Result<Vec<T>> {
    rows.into_iter()
        .map(|(j,)| serde_json::from_str(&j).map_err(|e| IntakeError::Invalid(e.to_string())))
        .collect()
}

/// Most rows one list call returns.
pub const MAX_LIST: i64 = 200;

impl Intake {
    /// One request, or `Unknown`.
    pub fn get_request(&self, id: &str) -> Result<Request> {
        let sql = format!("{ROW} WHERE id = ?1");
        let rows = self.store.read(|t| t.all::<(String,)>(&sql, [id]))?;
        parse(rows)?
            .pop()
            .ok_or_else(|| IntakeError::Unknown(id.into()))
    }

    /// Requests in `status` (or all but spam), soonest date first.
    pub fn list_requests(&self, status: Option<&str>, limit: i64) -> Result<Vec<Request>> {
        let lim = limit.clamp(1, MAX_LIST);
        let sql = format!(
            "{ROW} WHERE (?1 IS NULL AND status <> 'spam') OR status = ?1
             ORDER BY start_ms LIMIT ?2"
        );
        parse(
            self.store
                .read(|t| t.all::<(String,)>(&sql, (status, lim)))?,
        )
    }

    /// The request's log, oldest first.
    pub fn request_log(&self, id: &str) -> Result<Vec<ReqEvent>> {
        let sql = format!("{EVENT} WHERE request_id = ?1 ORDER BY seq");
        parse(self.store.read(|t| t.all::<(String,)>(&sql, [id]))?)
    }

    /// The outbox: log rows after `after` (a reader's cursor), oldest first. An accept
    /// row is the signal to create the event, the calendar entry and the mail.
    pub fn request_feed(&self, after: i64, limit: i64) -> Result<Vec<ReqEvent>> {
        let sql = format!("{EVENT} WHERE seq > ?1 ORDER BY seq LIMIT ?2");
        let lim = limit.clamp(1, MAX_LIST);
        parse(
            self.store
                .read(|t| t.all::<(String,)>(&sql, (after, lim)))?,
        )
    }

    /// `days` owner-local dates from `from`: `(date, "open" | why not)`. Why not is
    /// `blocked`, `closed` (weekday off), `busy` (day cap), `too_soon` or `too_far`.
    pub fn availability(&self, from: Date, days: i64) -> Result<Vec<(String, &'static str)>> {
        let r = self.req_rules();
        let now = self.now();
        let soon = r.day_of(now.saturating_add(r.lead_ms))?;
        let far = r.day_of(r.latest_ms(now)?)?;
        let sql = format!(
            "SELECT day, COUNT(*) FROM intake_requests WHERE {} GROUP BY day",
            LIVE.replace("?NOW", "?1")
        );
        let busy = self.store.read(|t| t.all::<(String, i64)>(&sql, [now]))?;
        let mut out = Vec::new();
        let mut d = from;
        for _ in 0..days.clamp(1, 62) {
            let key = d.to_string();
            let taken = busy.iter().find(|(k, _)| *k == key).map_or(0, |b| b.1);
            let why = match r.date_open(d) {
                Err(IntakeError::Blocked { .. }) => "blocked",
                Err(_) => "closed",
                Ok(()) if d < soon => "too_soon",
                Ok(()) if d > far => "too_far",
                Ok(()) if taken >= r.per_day => "busy",
                Ok(()) if self.day_busy(&r, d)? => "blocked",
                Ok(()) => "open",
            };
            out.push((key, why));
            d = d
                .tomorrow()
                .map_err(|_| IntakeError::Invalid("date overflows".into()))?;
        }
        Ok(out)
    }

    /// Does owner-local day `d` overlap outside busy time (the owner's own calendar)?
    fn day_busy(&self, r: &super::rules::ReqRules, d: Date) -> Result<bool> {
        let bad = |_| IntakeError::Invalid("date overflows".into());
        let start = d.to_zoned(r.zone.clone()).map_err(bad)?;
        let end = d
            .tomorrow()
            .and_then(|t| t.to_zoned(r.zone.clone()))
            .map_err(bad)?;
        Ok(self.busy_outside(
            start.timestamp().as_millisecond(),
            end.timestamp().as_millisecond(),
        ))
    }
}
