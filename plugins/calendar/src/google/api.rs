//! Calendar API v3 calls on the one chosen calendar: freebusy, event insert/update,
//! read (for drift) and delete. Times go out and come back as RFC 3339 UTC.

use jiff::Timestamp;
use serde_json::{json, Value};

use super::pkce::pct;
use super::{Call, Keep, Wire, API};
use crate::error::{CalError, Result};
use crate::provider::{Entry, Span};
use crate::store::Calendar;

fn rfc(ms: i64) -> Result<String> {
    Timestamp::from_millisecond(ms)
        .map(|t| t.to_string())
        .map_err(|_| CalError::Invalid("time out of range".into()))
}

fn ms_of(v: &Value) -> Option<i64> {
    let s = v.as_str().or_else(|| v.get("dateTime")?.as_str())?;
    s.parse::<Timestamp>().ok().map(|t| t.as_millisecond())
}

fn bad(what: &str) -> CalError {
    CalError::Fetch(format!("{what} answer unreadable"))
}

/// What the remote holds for one of our events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Remote {
    Gone,
    Live(Span),
}

impl Calendar {
    fn g_cal(&self) -> Result<String> {
        let c = self.g_conf()?.calendar_id;
        Ok(pct(if c.is_empty() { "primary" } else { &c }))
    }

    /// Busy spans on the chosen calendar overlapping `range` (start and end only).
    pub(crate) fn g_freebusy(&self, w: &dyn Wire, k: &dyn Keep, range: Span) -> Result<Vec<Span>> {
        let id = self.g_conf()?.calendar_id;
        let id = if id.is_empty() {
            "primary".to_string()
        } else {
            id
        };
        let body = json!({"timeMin": rfc(range.start_ms)?, "timeMax": rfc(range.end_ms)?,
            "items": [{"id": id}]});
        let call = Call::api("POST", format!("{API}/freeBusy"), Some(body.to_string()));
        let (status, raw) = self.g_send(w, k, &call)?;
        if status != 200 {
            return Err(CalError::Fetch(format!("freebusy answered {status}")));
        }
        let v: Value = serde_json::from_slice(&raw).map_err(|_| bad("freebusy"))?;
        let cal = v
            .get("calendars")
            .and_then(|c| c.get(&id))
            .ok_or_else(|| bad("freebusy"))?;
        if cal
            .get("errors")
            .is_some_and(|e| e.as_array().is_some_and(|a| !a.is_empty()))
        {
            return Err(CalError::Fetch("calendar not readable".into()));
        }
        let mut out: Vec<Span> = cal
            .get("busy")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|b| Span::new(ms_of(b.get("start")?)?, ms_of(b.get("end")?)?).ok())
            .collect();
        out.sort();
        Ok(out)
    }

    /// Insert our event, or update it in place (409: the id exists, maybe cancelled).
    pub(crate) fn g_put(&self, w: &dyn Wire, k: &dyn Keep, e: &Entry, id: &str) -> Result<()> {
        let body = json!({"id": id, "summary": e.summary, "location": e.place,
            "description": e.contact, "status": "confirmed", "transparency": "opaque",
            "start": {"dateTime": rfc(e.span.start_ms)?},
            "end": {"dateTime": rfc(e.span.end_ms)?}})
        .to_string();
        let base = format!("{API}/calendars/{}/events", self.g_cal()?);
        let ins = Call::api("POST", base.clone(), Some(body.clone()));
        let mut status = self.g_send(w, k, &ins)?.0;
        if status == 409 {
            let upd = Call::api("PUT", format!("{base}/{id}"), Some(body));
            status = self.g_send(w, k, &upd)?.0;
        }
        match status {
            200 | 201 => Ok(()),
            s => Err(CalError::Fetch(format!("event write answered {s}"))),
        }
    }

    /// Read one of our events back (drift check). Cancelled reads as gone.
    pub(crate) fn g_get(&self, w: &dyn Wire, k: &dyn Keep, id: &str) -> Result<Remote> {
        let url = format!("{API}/calendars/{}/events/{id}", self.g_cal()?);
        let (status, raw) = self.g_send(w, k, &Call::api("GET", url, None))?;
        match status {
            404 | 410 => return Ok(Remote::Gone),
            200 => {}
            s => return Err(CalError::Fetch(format!("event read answered {s}"))),
        }
        let v: Value = serde_json::from_slice(&raw).map_err(|_| bad("event"))?;
        if v.get("status").and_then(Value::as_str) == Some("cancelled") {
            return Ok(Remote::Gone);
        }
        let (s, e) = (v.get("start").and_then(ms_of), v.get("end").and_then(ms_of));
        let span = s
            .zip(e)
            .and_then(|(s, e)| Span::new(s, e).ok())
            .ok_or_else(|| bad("event"))?;
        Ok(Remote::Live(span))
    }

    /// Delete one of our events; already gone (404/410) is fine.
    pub(crate) fn g_delete(&self, w: &dyn Wire, k: &dyn Keep, id: &str) -> Result<()> {
        let url = format!("{API}/calendars/{}/events/{id}", self.g_cal()?);
        match self.g_send(w, k, &Call::api("DELETE", url, None))?.0 {
            200 | 204 | 404 | 410 => Ok(()),
            s => Err(CalError::Fetch(format!("event delete answered {s}"))),
        }
    }
}
