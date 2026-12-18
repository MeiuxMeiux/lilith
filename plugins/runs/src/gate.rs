//! The confirm gate. Inside one transaction every [`crate::Requirement`] is asked about the
//! dependent at the run's start; any "no" leaves the seat `pending_checks` (it keeps its
//! seat; the hold timer stops) and commits an audit event, and the caller gets
//! [`Error::Gate`] (HTTP 409). An admin override needs a reason and is audited.

use lilith_store::AuditEvent;

use crate::model::{Error, Result, Seat};
use crate::{run, tx, Runs};

/// The audit event; `data` is a JSON object (the kernel chain stores JSON only).
fn ev(by: &str, action: &str, seat: &str, note: String) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: by.into(),
        action: action.into(),
        target: format!("runs_seat:{seat}"),
        data: serde_json::json!({ "note": note }).to_string(),
    })
}

impl Runs {
    /// Move a held (or pending) seat to `confirmed` if every requirement says yes.
    pub fn confirm(&self, seat_id: &str, by: &str) -> Result<Seat> {
        self.decide(seat_id, by, None)
    }

    /// Staff override: confirm regardless of requirements, with a reason (>= 8 chars).
    pub fn override_confirm(&self, seat_id: &str, by: &str, reason: &str) -> Result<Seat> {
        if reason.trim().chars().count() < 8 {
            return Err(Error::Invalid("a reason of 8+ characters".into()));
        }
        self.decide(seat_id, by, Some(reason.trim()))
    }

    fn decide(&self, seat_id: &str, by: &str, why: Option<&str>) -> Result<Seat> {
        let now = self.now();
        self.db.write_audited(|t| {
            let s = match tx::seat(t, seat_id) {
                Ok(s) => s,
                Err(e) => return Ok((Err(e), None)),
            };
            let live_hold = s.state == "held" && s.hold_until.is_some_and(|h| h > now);
            if !(live_hold || s.state == "pending_checks") {
                let e = if s.state == "held" {
                    Error::Expired
                } else {
                    Error::State
                };
                return Ok((Err(e), None));
            }
            let r = match run::get(t, &s.run) {
                Ok(r) => r,
                Err(e) => return Ok((Err(e), None)),
            };
            let no: Vec<String> = self
                .gates
                .iter()
                .filter(|g| !g.ok(&s.dependent, r.starts_ms))
                .map(|g| g.name().to_string())
                .collect();
            if !no.is_empty() && why.is_none() {
                t.execute(
                    "UPDATE runs_seats SET state = 'pending_checks', hold_until = NULL,
                     updated_ms = ?2 WHERE id = ?1",
                    (seat_id, now),
                )?;
                tx::event(
                    t,
                    seat_id,
                    "gate_refused",
                    Some(&s.state),
                    "pending_checks",
                    by,
                    &no.join(","),
                    now,
                )?;
                let a = ev(by, "runs.confirm.refused", seat_id, no.join(","));
                return Ok((Err(Error::Gate(no)), a));
            }
            t.execute(
                "UPDATE runs_seats SET state = 'confirmed', hold_until = NULL, updated_ms = ?2
                 WHERE id = ?1",
                (seat_id, now),
            )?;
            let (action, note) = match why {
                Some(w) => ("override", format!("{w} (unmet: {})", no.join(","))),
                None => ("confirm", String::new()),
            };
            tx::event(
                t,
                seat_id,
                action,
                Some(&s.state),
                "confirmed",
                by,
                &note,
                now,
            )?;
            let a = ev(by, &format!("runs.{action}"), seat_id, note);
            Ok((tx::seat(t, seat_id), a))
        })?
    }
}
