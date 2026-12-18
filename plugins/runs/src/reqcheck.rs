//! Admin-defined seat checks (addendum §4): a configurable list, each set per seat with
//! who/when, every change a seat event and an audit event. The gate on them is
//! `confirm_checked` ([`crate::board_gate`]).

use lilith_store::{AuditEvent, Conn};
use serde::{Deserialize, Serialize};

use crate::model::{split, Error, Result};
use crate::{tx, Runs};

/// One check definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub required: bool,
    pub active: bool,
    pub sort: i64,
}

impl lilith_store::FromRow for Check {
    fn from_row(r: &lilith_store::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            label: r.get(1)?,
            required: r.get(2)?,
            active: r.get(3)?,
            sort: r.get(4)?,
        })
    }
}

pub(crate) fn audit(
    by: &str,
    action: &str,
    target: String,
    data: serde_json::Value,
) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: by.into(),
        action: action.into(),
        target,
        data: data.to_string(),
    })
}

/// Active required checks not green on `seat`, in board order.
pub(crate) fn unmet(t: &Conn<'_>, seat: &str) -> lilith_store::Result<Vec<String>> {
    let v: Vec<(String,)> = t.all(
        "SELECT c.id FROM runs_checks c LEFT JOIN runs_seat_checks s
           ON s.check_id = c.id AND s.seat_id = ?1
         WHERE c.active = 1 AND c.required = 1 AND COALESCE(s.ok, 0) = 0 ORDER BY c.sort, c.id",
        [seat],
    )?;
    Ok(v.into_iter().map(|(id,)| id).collect())
}

impl Runs {
    /// Every check, active or not, in board order.
    pub fn checks(&self) -> Result<Vec<Check>> {
        let q = "SELECT id, label, required, active, sort FROM runs_checks ORDER BY sort, id";
        Ok(self.db.read(|t| t.all(q, []))?)
    }

    /// Add or edit a check definition (id: 1..32 of [a-z0-9_]). Never deleted: deactivate.
    pub fn put_check(&self, c: &Check, by: &str) -> Result<()> {
        let id_ok = (1..=32).contains(&c.id.len())
            && c.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !id_ok || c.label.trim().is_empty() || c.label.len() > 120 {
            return Err(Error::Invalid("id 1..32 [a-z0-9_], label 1..120".into()));
        }
        let now = self.now();
        Ok(self.db.write_audited(|t| {
            t.execute(
                "INSERT INTO runs_checks (id, label, required, active, sort, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (id) DO UPDATE SET label = ?2,
                 required = ?3, active = ?4, sort = ?5",
                rusqlite::params![c.id, c.label.trim(), c.required, c.active, c.sort, now],
            )?;
            let d = serde_json::to_value(c).unwrap_or_default();
            Ok((
                (),
                audit(by, "runs.check.define", format!("runs_check:{}", c.id), d),
            ))
        })?)
    }

    /// Set one check on one seat (who/when kept; history in the seat events).
    pub fn set_check(&self, seat: &str, check: &str, ok: bool, note: &str, by: &str) -> Result<()> {
        if note.len() > 500 {
            return Err(Error::Invalid("note <= 500".into()));
        }
        let now = self.now();
        self.db.write_audited(|t| {
            let s = match tx::seat(t, seat) {
                Ok(s) => s,
                Err(e) => return split(Err(e)).map(|r| (r, None)),
            };
            if t.opt::<(String,)>("SELECT id FROM runs_checks WHERE id = ?1", [check])?
                .is_none()
            {
                return Ok((Err(Error::Unknown), None));
            }
            t.execute(
                "INSERT INTO runs_seat_checks (seat_id, check_id, ok, by_user, note, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (seat_id, check_id) DO UPDATE
                 SET ok = ?3, by_user = ?4, note = ?5, at_ms = ?6",
                rusqlite::params![seat, check, ok, by, note, now],
            )?;
            let line = format!("{check}={} {note}", if ok { "yes" } else { "no" });
            tx::event(
                t,
                seat,
                "check",
                Some(&s.state),
                &s.state,
                by,
                line.trim(),
                now,
            )?;
            let d = serde_json::json!({ "check": check, "ok": ok, "note": note });
            Ok((
                Ok(()),
                audit(by, "runs.check", format!("runs_seat:{seat}"), d),
            ))
        })?
    }
}
