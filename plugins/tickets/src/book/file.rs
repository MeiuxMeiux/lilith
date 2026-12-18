//! SEC-T3: a report and its screenshots in ONE write transaction. The shared quota is
//! read inside that transaction and checked for the whole upload (originals + width
//! variants) before the ticket row or any object exists, so a 507 leaves nothing and
//! two racing posts cannot both squeeze under the limit.

use lilith_media::{Ingested, MediaError, Prepared};
use lilith_storage::ObjectStore;
use lilith_store::{AuditEvent, Conn, Ulid};

use super::{event, ticket, Book, NewTicket};
use crate::row::{Attachment, Ticket, ATTACH_COLS};
use crate::{Reporter, Result};

impl Book {
    /// File `t` with its screenshots (each already through
    /// [`prepare`](lilith_media::prepare)) against the shared `limit`. Over quota is
    /// `Media(OverQuota)` and nothing is stored: no ticket, no attachment, no object.
    pub fn file<S: ObjectStore>(
        &self,
        objects: &S,
        t: &NewTicket,
        shots: &[Prepared],
        limit: u64,
    ) -> Result<Ticket> {
        self.file_with(objects, t, shots, limit, |_, _| None)
    }

    /// [`Book::file`] whose hook, given the ticket and its attachment rows, names the
    /// audit event (SEC-T11) the store handle's host sink appends in the same write,
    /// after the walled closure. A refused append rolls the whole filing back.
    pub fn file_with<S: ObjectStore>(
        &self,
        objects: &S,
        t: &NewTicket,
        shots: &[Prepared],
        limit: u64,
        hook: impl FnOnce(&Ticket, &[Attachment]) -> Option<AuditEvent>,
    ) -> Result<Ticket> {
        let page_url = self.checked(t)?;
        let now = (self.clock)();
        let actor = match &t.reporter {
            Reporter::User(u) => u.as_str(),
            Reporter::Anon(_) => "anon",
        };
        self.write_audited(|c| {
            over(c, shots.iter().map(Prepared::need).sum(), limit)?;
            let ticket = insert(c, t, page_url.as_deref(), now)?;
            let mut rows = Vec::with_capacity(shots.len());
            for p in shots {
                rows.push(shot_row(c, &ticket.id, actor, &p.store(objects)?, now)?);
            }
            let ev = hook(&ticket, &rows);
            Ok((ticket, ev))
        })
    }

    /// Bytes every ticket screenshot holds now (originals + variants).
    pub fn quota_used(&self) -> Result<u64> {
        self.read(used)
    }
}

/// Insert `t` (already checked) with the next number and its `created` event.
pub(super) fn insert(
    c: &Conn<'_>,
    t: &NewTicket,
    page_url: Option<&str>,
    now: i64,
) -> Result<Ticket> {
    let id = Ulid::new().to_string();
    let (rk, who) = t.reporter.parts();
    c.execute(
        "INSERT INTO tickets_tickets (id, number, title, body, kind, reporter_kind,
            reporter, page_url, user_agent, created_at, updated_at)
         VALUES (?1, (SELECT COALESCE(MAX(number), 0) + 1 FROM tickets_tickets),
            ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        rusqlite::params![
            id,
            t.title,
            t.body,
            t.kind.as_str(),
            rk,
            who,
            page_url,
            t.user_agent,
            now
        ],
    )?;
    event(c, &id, "created", t.kind.as_str(), who, now)?;
    ticket(c, &id)
}

/// Stored charge from the database; rows from before SEC-T3 count their original.
pub(super) fn used(c: &Conn<'_>) -> Result<u64> {
    let q = "SELECT COALESCE(SUM(MAX(bytes, charged)), 0) FROM tickets_attachments";
    let (n,): (i64,) = c.one(q, [])?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// `OverQuota` when `need` more bytes do not fit under `limit` (read inside the tx).
pub(super) fn over(c: &Conn<'_>, need: u64, limit: u64) -> Result<()> {
    let used = used(c)?;
    if used.saturating_add(need) > limit {
        return Err(MediaError::OverQuota { used, need, limit }.into());
    }
    Ok(())
}

/// One attachment row (charge included) and its `attach` event.
pub(super) fn shot_row(
    c: &Conn<'_>,
    id: &str,
    actor: &str,
    got: &Ingested,
    now: i64,
) -> Result<Attachment> {
    let (o, aid) = (&got.original, Ulid::new().to_string());
    let n = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
    c.execute(
        "INSERT INTO tickets_attachments (id, ticket_id, media_key, mime, width,
            height, bytes, charged, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            aid,
            id,
            o.key.as_str(),
            o.mime,
            o.width,
            o.height,
            n(o.bytes),
            n(got.charged),
            now
        ],
    )?;
    event(c, id, "attach", o.key.as_str(), actor, now)?;
    let sql = format!("SELECT {ATTACH_COLS} FROM tickets_attachments WHERE id = ?1");
    Ok(c.one(&sql, [&aid])?)
}
