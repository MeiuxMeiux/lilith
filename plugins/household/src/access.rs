//! The profile access log: every view or change of household profile data (actor,
//! subject, action, view|change, reason). Insert-only (triggers); written in the same
//! transaction as the read or change it records. A general audit other profile
//! features reuse via [`Household::log`] (subject = guardian user or dependent id).

use lilith_store::{params, Conn, FromRow, Row};
use serde::Serialize;

use crate::model::Result;
use crate::Household;

/// View or change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    View,
    Change,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::View => "view",
            Kind::Change => "change",
        }
    }
}

/// One access-log row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub at: i64,
    pub actor: String,
    pub subject: String,
    pub action: String,
    pub kind: String,
    pub reason: String,
}

/// Append one row on `c` (inside the caller's transaction).
pub(crate) fn put(
    c: &Conn<'_>,
    at: i64,
    actor: &str,
    subject: &str,
    action: &str,
    kind: Kind,
    reason: &str,
) -> lilith_store::Result<()> {
    c.execute(
        "INSERT INTO household_access_log (at, actor, subject, action, kind, reason) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![at, actor, subject, action, kind.word(), reason],
    )?;
    Ok(())
}

impl Household {
    /// Record a view or change of profile data by another feature (e.g. notes, files).
    pub fn log(
        &self,
        actor: &str,
        subject: &str,
        action: &str,
        kind: Kind,
        reason: &str,
    ) -> Result<()> {
        let now = self.now();
        self.db
            .write(|c| put(c, now, actor, subject, action, kind, reason))?;
        Ok(())
    }

    /// The log for `subject` (all subjects when empty), newest first, at most `limit`.
    pub fn access_log(&self, subject: &str, limit: i64) -> Result<Vec<Entry>> {
        Ok(self.db.read(|c| {
            c.all::<Entry>(
                "SELECT at, actor, subject, action, kind, reason FROM household_access_log \
                 WHERE ?1 = '' OR subject = ?1 ORDER BY id DESC LIMIT ?2",
                params![subject, limit.clamp(1, 500)],
            )
        })?)
    }
}

impl FromRow for Entry {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Entry {
            at: r.get(0)?,
            actor: r.get(1)?,
            subject: r.get(2)?,
            action: r.get(3)?,
            kind: r.get(4)?,
            reason: r.get(5)?,
        })
    }
}
