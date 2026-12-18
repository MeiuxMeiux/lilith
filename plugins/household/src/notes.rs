//! Staff-only profile notes (author, time, pinned). Internal: no guardian route, export or
//! portal call reads this table. Adding or pinning a note is an access-log change; adding
//! one also appends a `note` event to the timeline.

use lilith_store::{params, FromRow, Row, Ulid};
use serde::Serialize;

use crate::access::{put, Kind};
use crate::model::{Error, Result};
use crate::timeline::{add, known, Subject};
use crate::Household;

pub const MAX_NOTE: usize = 2000;

/// One note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub id: String,
    pub body: String,
    pub author: String,
    pub at: i64,
    pub pinned: bool,
}

impl FromRow for Note {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Note {
            id: r.get(0)?,
            body: r.get(1)?,
            author: r.get(2)?,
            at: r.get(3)?,
            pinned: r.get::<_, i64>(4)? != 0,
        })
    }
}

const COLS: &str = "id, body, author, at, pinned";

impl Household {
    /// Add a note by staff member `author`.
    pub fn add_note(&self, author: &str, s: &Subject, body: &str, pinned: bool) -> Result<Note> {
        let body = body.trim();
        if body.is_empty() || body.chars().count() > MAX_NOTE || body.contains('\0') {
            return Err(Error::Invalid("body"));
        }
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write(|c| {
            Ok(known(c, s).and_then(|()| {
                c.execute(
                    "INSERT INTO household_notes (id, subject_kind, subject, body, author, at, \
                     pinned, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6)",
                    params![id, s.word(), s.id, body, author, now, pinned],
                )?;
                add(c, s, "note", "Staff note added", author, now)?;
                put(c, now, author, &s.id, "note.add", Kind::Change, "")?;
                Ok(())
            }))
        })??;
        Ok(Note {
            id,
            body: body.into(),
            author: author.into(),
            at: now,
            pinned,
        })
    }

    /// Pin or unpin a note on this subject.
    pub fn pin_note(&self, actor: &str, s: &Subject, id: &str, pinned: bool) -> Result<Note> {
        let now = self.now();
        let sql = format!(
            "SELECT {COLS} FROM household_notes WHERE id = ?1 AND subject_kind = ?2 AND subject = ?3"
        );
        self.db.write(|c| {
            let n = c.execute(
                "UPDATE household_notes SET pinned = ?1, updated = ?2 \
                 WHERE id = ?3 AND subject_kind = ?4 AND subject = ?5",
                params![pinned, now, id, s.word(), s.id],
            )?;
            if n == 0 {
                return Ok(Err(Error::Unknown));
            }
            let what = if pinned { "note.pin" } else { "note.unpin" };
            put(c, now, actor, &s.id, what, Kind::Change, "")?;
            Ok(Ok(c.one::<Note>(&sql, params![id, s.word(), s.id])?))
        })?
    }

    /// Notes for staff, pinned first then newest (the caller logs the profile view).
    pub fn notes(&self, s: &Subject) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {COLS} FROM household_notes WHERE subject_kind = ?1 AND subject = ?2 \
             ORDER BY pinned DESC, at DESC, id DESC LIMIT 500"
        );
        Ok(self
            .db
            .read(|c| c.all::<Note>(&sql, params![s.word(), s.id]))?)
    }
}
