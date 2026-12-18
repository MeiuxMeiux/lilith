//! The checks gate: `confirm_checked` confirms only when every active required check is
//! green ([`crate::reqcheck`]), then asks the host requirements ([`crate::gate`]); an
//! override needs a logged reason and names the unmet checks.

use crate::model::{split, Error, Result, Seat};
use crate::reqcheck::{audit, unmet};
use crate::{tx, Runs};

impl Runs {
    /// Confirm only when every active required check is green (else `pending_checks`,
    /// an event, an audit and [`Error::Gate`] naming them), then the host requirements.
    pub fn confirm_checked(&self, seat: &str, by: &str) -> Result<Seat> {
        let now = self.now();
        self.db.write_audited(|t| {
            let s = match tx::seat(t, seat) {
                Ok(s) => s,
                Err(e) => return split(Err(e)).map(|r| (r, None)),
            };
            let live =
                s.state == "pending_checks" || (s.state == "held" && s.hold_until > Some(now));
            let no = unmet(t, seat)?;
            if !live || no.is_empty() {
                return Ok((Ok(()), None));
            }
            t.execute(
                "UPDATE runs_seats SET state = 'pending_checks', hold_until = NULL, updated_ms = ?2
                 WHERE id = ?1",
                (seat, now),
            )?;
            tx::event(
                t,
                seat,
                "checks_refused",
                Some(&s.state),
                "pending_checks",
                by,
                &no.join(","),
                now,
            )?;
            let d = serde_json::json!({ "note": no.join(",") });
            Ok((
                Err(Error::Gate(no)),
                audit(by, "runs.confirm.refused", format!("runs_seat:{seat}"), d),
            ))
        })??;
        self.confirm(seat, by)
    }

    /// Staff override with a logged reason (8+ chars); the unmet checks go in the note.
    pub fn override_checked(&self, seat: &str, by: &str, reason: &str) -> Result<Seat> {
        if reason.trim().chars().count() < 8 {
            return Err(Error::Invalid("a reason of 8+ characters".into()));
        }
        let no = self.db.read(|t| unmet(t, seat))?;
        let why = if no.is_empty() {
            reason.trim().to_string()
        } else {
            format!("{} [checks: {}]", reason.trim(), no.join(","))
        };
        self.override_confirm(seat, by, &why)
    }
}
