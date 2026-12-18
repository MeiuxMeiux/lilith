//! The admin list (W7-05b contract: `GET /admin/api/tickets?status=&kind=&q=`)
//! and one shot by id for serving.

use rusqlite::Row;
use serde::Serialize;

use super::Book;
use crate::model::{Kind, Status};
use crate::row::{Attachment, ATTACH_COLS};
use crate::{Error, Result};

/// List filters; `None` = any. `q` matches the title (case-insensitive, literal).
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub status: Option<Status>,
    pub kind: Option<Kind>,
    pub q: Option<String>,
    pub include_hidden: bool,
}

/// One list row, shaped as the contract's JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub kind: Kind,
    pub status: Status,
    pub created: i64,
    pub comments: i64,
    pub shots: i64,
}

impl lilith_store::FromRow for Summary {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = r.get(3)?;
        let status: String = r.get(4)?;
        Ok(Self {
            id: r.get(0)?,
            number: r.get(1)?,
            title: r.get(2)?,
            kind: Kind::parse(&kind).unwrap_or(Kind::Bug),
            status: Status::parse(&status).unwrap_or(Status::New),
            created: r.get(5)?,
            comments: r.get(6)?,
            shots: r.get(7)?,
        })
    }
}

impl Book {
    /// Summaries newest first, filtered. Comment counts include internal ones
    /// (this is a staff view).
    pub fn summaries(&self, f: &Filter) -> Result<Vec<Summary>> {
        let like = f.q.as_deref().map(|q| {
            let esc = q
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{esc}%")
        });
        self.read(|c| {
            Ok(c.all(
                "SELECT t.id, t.number, t.title, t.kind, t.status, t.created_at,
                    (SELECT COUNT(*) FROM tickets_comments m WHERE m.ticket_id = t.id),
                    (SELECT COUNT(*) FROM tickets_attachments a WHERE a.ticket_id = t.id)
                 FROM tickets_tickets t
                 WHERE (t.hidden = 0 OR ?1) AND (?2 IS NULL OR t.status = ?2)
                   AND (?3 IS NULL OR t.kind = ?3)
                   AND (?4 IS NULL OR t.title LIKE ?4 ESCAPE '\\')
                 ORDER BY t.number DESC",
                rusqlite::params![
                    f.include_hidden,
                    f.status.map(Status::as_str),
                    f.kind.map(Kind::as_str),
                    like
                ],
            )?)
        })
    }

    /// One shot of one ticket (a shot id under another ticket is not found).
    pub fn shot(&self, id: &str, shot: &str) -> Result<Attachment> {
        let sql = format!(
            "SELECT {ATTACH_COLS} FROM tickets_attachments WHERE ticket_id = ?1 AND id = ?2"
        );
        self.read(|c| {
            c.opt(&sql, [id, shot])?
                .ok_or_else(|| Error::NoTicket(format!("{id}/{shot}")))
        })
    }
}
