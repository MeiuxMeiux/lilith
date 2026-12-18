//! Comments, and the reporter view (internal comments never leave staff hands).

use lilith_store::{Conn, Ulid};

use super::{event, ticket, Book};
use crate::check::{self, COMMENT_MAX};
use crate::model::Reporter;
use crate::row::{Attachment, Comment, Ticket, ATTACH_COLS, COMMENT_COLS};
use crate::{Error, Result};

/// What the reporter may see of their own ticket: no internal comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReporterView {
    pub ticket: Ticket,
    pub comments: Vec<Comment>,
    pub attachments: Vec<Attachment>,
}

impl Book {
    /// Add a plain-text comment; `internal` ones are staff-only.
    pub fn comment(&self, id: &str, author: &str, body: &str, internal: bool) -> Result<Comment> {
        check::text("comment", body, COMMENT_MAX)?;
        let cid = Ulid::new().to_string();
        let now = (self.clock)();
        self.write(|c| {
            ticket(c, id)?;
            c.execute(
                "INSERT INTO tickets_comments (id, ticket_id, author, body, internal, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![cid, id, author, body, internal, now],
            )?;
            c.execute(
                "UPDATE tickets_tickets SET updated_at = ?2 WHERE id = ?1",
                rusqlite::params![id, now],
            )?;
            let kind = if internal { "internal" } else { "public" };
            event(c, id, "comment", kind, author, now)?;
            let sql = format!("SELECT {COMMENT_COLS} FROM tickets_comments WHERE id = ?1");
            Ok(c.one(&sql, [&cid])?)
        })
    }

    /// Every comment, internal included (staff view), oldest first.
    pub fn comments(&self, id: &str) -> Result<Vec<Comment>> {
        self.read(|c| comments(c, id, true))
    }

    /// The ticket's screenshots, oldest first.
    pub fn attachments(&self, id: &str) -> Result<Vec<Attachment>> {
        self.read(|c| attachments(c, id))
    }

    /// The reporter's view of their own ticket. Someone else asking gets
    /// [`Error::NoTicket`] (no hint that the ticket exists).
    pub fn reporter_view(&self, id: &str, who: &Reporter) -> Result<ReporterView> {
        self.read(|c| {
            let t = ticket(c, id)?;
            if &t.reporter != who {
                return Err(Error::NoTicket(id.to_string()));
            }
            Ok(ReporterView {
                comments: comments(c, id, false)?,
                attachments: attachments(c, id)?,
                ticket: t,
            })
        })
    }
}

fn comments(c: &Conn<'_>, id: &str, internal: bool) -> Result<Vec<Comment>> {
    let sql = format!(
        "SELECT {COMMENT_COLS} FROM tickets_comments
         WHERE ticket_id = ?1 AND (internal = 0 OR ?2) ORDER BY created_at, id"
    );
    Ok(c.all(&sql, rusqlite::params![id, internal])?)
}

pub(super) fn attachments(c: &Conn<'_>, id: &str) -> Result<Vec<Attachment>> {
    let sql = format!(
        "SELECT {ATTACH_COLS} FROM tickets_attachments WHERE ticket_id = ?1
         ORDER BY created_at, id"
    );
    Ok(c.all(&sql, [id])?)
}
