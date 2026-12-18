//! The book over the host-built handle walled to `tickets_` (SECURITY-REVIEW-1 P9): tickets, comments, attachments, events.
//! Every change writes its row and its `tickets_events` line in one transaction.

mod attach;
mod file;
mod notes;
mod status;
mod summary;
mod tx;

use std::fmt;
use std::sync::Arc;

use lilith_store::{Conn, PluginStore};

use file::insert;

pub use attach::decode_shot;
pub use notes::ReporterView;
pub use summary::{Filter, Summary};

use crate::check::{self, BODY_MAX, TITLE_MAX, USER_AGENT_MAX};
use crate::model::{Kind, Reporter};
use crate::row::{Event, Ticket, TICKET_COLS};
use crate::{Error, Result};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// A new ticket as submitted. Every field is checked; none is trimmed or cut.
#[derive(Debug, Clone)]
pub struct NewTicket {
    pub title: String,
    pub body: String,
    pub kind: Kind,
    pub reporter: Reporter,
    pub page_url: Option<String>,
    pub user_agent: String,
}

/// The ticket book handle. Cheap to clone.
#[derive(Clone)]
pub struct Book {
    store: PluginStore,
    clock: Clock,
    origin: String,
}

impl fmt::Debug for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Book")
            .field("origin", &self.origin)
            .finish()
    }
}

impl Book {
    /// A book over a migrated store; `origin` is the product's own origin
    /// (`https://host[:port]`), the only one a `page_url` may point at.
    pub fn new(store: PluginStore, clock: Clock, origin: &str) -> Result<Self> {
        let origin = check::origin(origin)?;
        Ok(Self {
            store,
            clock,
            origin,
        })
    }

    /// File a ticket; it gets the next per-product number and status `new`.
    pub fn create(&self, t: &NewTicket) -> Result<Ticket> {
        let page_url = self.checked(t)?;
        let now = (self.clock)();
        self.write(|c| insert(c, t, page_url.as_deref(), now))
    }

    /// Every field cap and the page_url guard; the URL to store.
    fn checked(&self, t: &NewTicket) -> Result<Option<String>> {
        check::line("title", &t.title, TITLE_MAX, true)?;
        check::text("body", &t.body, BODY_MAX)?;
        check::line("user_agent", &t.user_agent, USER_AGENT_MAX, false)?;
        match &t.page_url {
            Some(u) => Ok(Some(check::page_url(&self.origin, u)?)),
            None => Ok(None),
        }
    }

    /// One ticket by id (staff view; hidden included).
    pub fn get(&self, id: &str) -> Result<Ticket> {
        self.read(|c| ticket(c, id))
    }

    /// Tickets newest first; hidden ones only when asked for.
    pub fn list(&self, include_hidden: bool) -> Result<Vec<Ticket>> {
        let sql = format!(
            "SELECT {TICKET_COLS} FROM tickets_tickets WHERE hidden = 0 OR ?1
             ORDER BY number DESC"
        );
        self.read(|c| Ok(c.all(&sql, [include_hidden])?))
    }

    /// The ticket's event log, oldest first.
    pub fn events(&self, id: &str) -> Result<Vec<Event>> {
        self.read(|c| {
            Ok(c.all(
                "SELECT kind, detail, actor, at FROM tickets_events
                 WHERE ticket_id = ?1 ORDER BY id",
                [id],
            )?)
        })
    }
}

fn ticket(c: &Conn<'_>, id: &str) -> Result<Ticket> {
    let sql = format!("SELECT {TICKET_COLS} FROM tickets_tickets WHERE id = ?1");
    c.opt(&sql, [id])?
        .ok_or_else(|| Error::NoTicket(id.to_string()))
}

/// Append one event line. The only statement that touches `tickets_events`
/// besides SELECT: the log is append-only by construction.
pub(crate) fn event(
    c: &Conn<'_>,
    id: &str,
    kind: &str,
    detail: &str,
    actor: &str,
    at: i64,
) -> Result<()> {
    c.execute(
        "INSERT INTO tickets_events (ticket_id, kind, detail, actor, at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![id, kind, detail, actor, at],
    )?;
    Ok(())
}
