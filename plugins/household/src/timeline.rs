//! Profile subjects and their history timeline. A subject is a guardian (member id) or a
//! kid (dependent id). Other modules append events with [`Household::record`] (booking,
//! payment, check, message, check-in/out, incident); notes append their own. Insert-only.

use lilith_store::{params, Conn, FromRow, Row};
use serde::Serialize;

use crate::access::{put, Kind};
use crate::model::{text, Error, Result};
pub(crate) use crate::subject::known;
pub use crate::subject::{Profile, Subject};
use crate::Household;

/// The event types a timeline takes.
pub const EVENTS: &[&str] = &[
    "booking", "payment", "check", "message", "note", "checkin", "checkout", "incident",
];
pub const MAX_EVENT: usize = 200;

/// One timeline row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
    pub by: String,
    pub at: i64,
}

impl FromRow for Event {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Event {
            kind: r.get(0)?,
            text: r.get(1)?,
            by: r.get(2)?,
            at: r.get(3)?,
        })
    }
}

/// Append on `c` (inside the caller's transaction).
pub(crate) fn add(
    c: &Conn<'_>,
    s: &Subject,
    kind: &str,
    txt: &str,
    by: &str,
    at: i64,
) -> Result<()> {
    if !EVENTS.contains(&kind) {
        return Err(Error::Invalid("type"));
    }
    let t = text(txt, MAX_EVENT, "text")?;
    c.execute(
        "INSERT INTO household_timeline (subject_kind, subject, type, text, by_user, at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![s.word(), s.id, kind, t, by, at],
    )?;
    Ok(())
}

impl Household {
    /// Another module records an event on a profile (e.g. `checkin` by a staff member).
    pub fn record(&self, s: &Subject, kind: &str, txt: &str, by: &str) -> Result<()> {
        let now = self.now();
        self.db.write(|c| {
            Ok(known(c, s)
                .and_then(|()| add(c, s, kind, txt, by, now))
                .and_then(|()| {
                    let action = format!("timeline.{kind}");
                    Ok(put(c, now, by, &s.id, &action, Kind::Change, "")?)
                }))
        })?
    }

    /// Log a staff view of the profile; a kid's (name, guardian, photo consent) come back.
    pub fn view(&self, actor: &str, s: &Subject) -> Result<Option<(String, String, bool)>> {
        let now = self.now();
        self.db.write(|c| {
            Ok(known(c, s).and_then(|()| {
                put(c, now, actor, &s.id, "profile.view", Kind::View, "")?;
                let kid = c.opt::<(String, String, bool)>(
                    "SELECT display_name, guardian_user, photo_consent_by IS NOT NULL \
                     AND purged_at IS NULL FROM household_dependents WHERE id = ?1",
                    [&s.id],
                )?;
                Ok(kid.filter(|_| s.kind == Profile::Kid))
            }))
        })?
    }

    /// The timeline, newest first, at most `limit` rows.
    pub fn timeline(&self, s: &Subject, limit: i64) -> Result<Vec<Event>> {
        Ok(self.db.read(|c| {
            c.all::<Event>(
                "SELECT type, text, by_user, at FROM household_timeline \
                 WHERE subject_kind = ?1 AND subject = ?2 ORDER BY at DESC, id DESC LIMIT ?3",
                params![s.word(), s.id, limit.clamp(1, 500)],
            )
        })?)
    }
}
