//! Status moves (transitions table enforced) and hiding spam (never deleting).

use super::{event, ticket, Book};
use crate::model::Status;
use crate::row::Ticket;
use crate::{Error, Result};

impl Book {
    /// Move a ticket along the transitions table; anything else is refused.
    pub fn set_status(&self, id: &str, to: Status, actor: &str) -> Result<Ticket> {
        let now = (self.clock)();
        self.write(|c| {
            let from = ticket(c, id)?.status;
            if !from.can_move(to) {
                return Err(Error::BadTransition { from, to });
            }
            c.execute(
                "UPDATE tickets_tickets SET status = ?2, updated_at = ?3 WHERE id = ?1",
                rusqlite::params![id, to.as_str(), now],
            )?;
            let detail = format!("{}->{}", from.as_str(), to.as_str());
            event(c, id, "status", &detail, actor, now)?;
            ticket(c, id)
        })
    }

    /// Spam: status wontfix plus the hidden flag, in one write, from any status (a
    /// logged moderator action beside the transitions table). Nothing is deleted;
    /// a reopen (wontfix -> triaged) still works and [`Book::unhide`] clears the flag.
    pub fn hide(&self, id: &str, actor: &str) -> Result<Ticket> {
        self.flag(id, true, actor)
    }

    /// Clear the hidden flag (status is left as it is).
    pub fn unhide(&self, id: &str, actor: &str) -> Result<Ticket> {
        self.flag(id, false, actor)
    }

    fn flag(&self, id: &str, hidden: bool, actor: &str) -> Result<Ticket> {
        let now = (self.clock)();
        self.write(|c| {
            let t = ticket(c, id)?;
            let to = if hidden { Status::Wontfix } else { t.status };
            c.execute(
                "UPDATE tickets_tickets SET status = ?2, hidden = ?3, updated_at = ?4
                 WHERE id = ?1",
                rusqlite::params![id, to.as_str(), hidden, now],
            )?;
            if to != t.status {
                let detail = format!("{}->{}", t.status.as_str(), to.as_str());
                event(c, id, "status", &detail, actor, now)?;
            }
            event(
                c,
                id,
                if hidden { "hide" } else { "unhide" },
                "",
                actor,
                now,
            )?;
            ticket(c, id)
        })
    }
}
