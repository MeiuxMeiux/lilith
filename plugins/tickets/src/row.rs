//! Row types and their column lists.

use rusqlite::Row;
use serde::Serialize;

use crate::model::{Kind, Reporter, Status};

/// One ticket (a row of `tickets_tickets`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub body: String,
    pub kind: Kind,
    pub status: Status,
    pub hidden: bool,
    pub reporter: Reporter,
    pub page_url: Option<String>,
    pub user_agent: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) const TICKET_COLS: &str = "id, number, title, body, kind, status, hidden, \
     reporter_kind, reporter, page_url, user_agent, created_at, updated_at";

impl lilith_store::FromRow for Ticket {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = r.get(4)?;
        let status: String = r.get(5)?;
        let rk: String = r.get(7)?;
        Ok(Self {
            id: r.get(0)?,
            number: r.get(1)?,
            title: r.get(2)?,
            body: r.get(3)?,
            // CHECK constraints keep both in their closed sets.
            kind: Kind::parse(&kind).unwrap_or(Kind::Bug),
            status: Status::parse(&status).unwrap_or(Status::New),
            hidden: r.get(6)?,
            reporter: Reporter::from_parts(&rk, r.get(8)?),
            page_url: r.get(9)?,
            user_agent: r.get(10)?,
            created_at: r.get(11)?,
            updated_at: r.get(12)?,
        })
    }
}

/// One comment. `internal` comments never reach the reporter view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub id: String,
    pub ticket_id: String,
    pub author: String,
    pub body: String,
    pub internal: bool,
    pub created_at: i64,
}

pub(crate) const COMMENT_COLS: &str = "id, ticket_id, author, body, internal, created_at";

impl lilith_store::FromRow for Comment {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            ticket_id: r.get(1)?,
            author: r.get(2)?,
            body: r.get(3)?,
            internal: r.get(4)?,
            created_at: r.get(5)?,
        })
    }
}

/// One screenshot: a media manifest key (never a URL) and its stored size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    pub id: String,
    pub ticket_id: String,
    pub media_key: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub bytes: i64,
}

pub(crate) const ATTACH_COLS: &str = "id, ticket_id, media_key, mime, width, height, bytes";

impl lilith_store::FromRow for Attachment {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            ticket_id: r.get(1)?,
            media_key: r.get(2)?,
            mime: r.get(3)?,
            width: r.get(4)?,
            height: r.get(5)?,
            bytes: r.get(6)?,
        })
    }
}

/// One append-only event (status, comment, attach, hide).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    pub kind: String,
    pub detail: String,
    pub actor: String,
    pub at: i64,
}

impl lilith_store::FromRow for Event {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            kind: r.get(0)?,
            detail: r.get(1)?,
            actor: r.get(2)?,
            at: r.get(3)?,
        })
    }
}
