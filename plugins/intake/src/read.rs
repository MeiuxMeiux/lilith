//! Reads: one inquiry, its event history.

use lilith_store::Ulid;

use crate::error::{IntakeError, Result};
use crate::intake::Intake;
use crate::machine::Status;
use crate::model::{Event, Inquiry};

impl Intake {
    /// One inquiry, or `Unknown`.
    pub fn inquiry(&self, id: Ulid) -> Result<Inquiry> {
        let row = self.store.read(|t| {
            let a = t.opt::<(String, String, String, bool)>(
                "SELECT contact, need, source, flagged FROM intake_inquiries WHERE id = ?1",
                [id],
            )?;
            let b = t.opt::<(String, i64)>(
                "SELECT status, created_ms FROM intake_inquiries WHERE id = ?1",
                [id],
            )?;
            Ok(a.zip(b))
        })?;
        let ((contact, need, source, flagged), (status, created_ms)) =
            row.ok_or_else(|| IntakeError::Unknown(id.to_string()))?;
        let status = Status::parse(&status)
            .ok_or_else(|| IntakeError::Invalid(format!("stored status {status:?}")))?;
        Ok(Inquiry {
            id,
            contact,
            need,
            source,
            flagged,
            status,
            created_ms,
        })
    }

    /// Every status change of one inquiry, oldest first.
    pub fn events(&self, id: Ulid) -> Result<Vec<Event>> {
        let rows = self.store.read(|t| {
            t.all::<(String, Option<String>, String, i64)>(
                "SELECT action, from_s, to_s, at_ms FROM intake_events
                 WHERE inquiry_id = ?1 ORDER BY seq",
                [id],
            )
        })?;
        Ok(rows
            .into_iter()
            .map(|(action, from, to, at_ms)| Event {
                action,
                from,
                to,
                at_ms,
            })
            .collect())
    }
}
