//! Row helpers run inside a caller's transaction: status read, the legal move plus its
//! event row (always together), and the newest quote revision.

use lilith_store::{Conn, Ulid};

use crate::error::{IntakeError, Result};
use crate::machine::{next, Action, Status};

/// The inquiry's status, or `Unknown`.
pub(crate) fn status_of(t: &Conn<'_>, id: Ulid) -> Result<Status> {
    let s = t.opt::<(String,)>("SELECT status FROM intake_inquiries WHERE id = ?1", [id])?;
    s.and_then(|(s,)| Status::parse(&s))
        .ok_or_else(|| IntakeError::Unknown(id.to_string()))
}

/// Look up the move for `action` from the current status (typed refusal if illegal).
pub(crate) fn plan(t: &Conn<'_>, id: Ulid, action: Action) -> Result<(Status, Status)> {
    let from = status_of(t, id)?;
    Ok((from, next(from, action)?.to))
}

/// Apply a planned move and append its event row, in the caller's transaction.
pub(crate) fn apply(
    t: &Conn<'_>,
    id: Ulid,
    action: Action,
    (from, to): (Status, Status),
    now: i64,
) -> lilith_store::Result<()> {
    if from != to {
        t.execute(
            "UPDATE intake_inquiries SET status = ?2 WHERE id = ?1",
            (id, to.as_str()),
        )?;
    }
    event(t, id, action.as_str(), Some(from), to, now)
}

pub(crate) fn event(
    t: &Conn<'_>,
    id: Ulid,
    action: &str,
    from: Option<Status>,
    to: Status,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO intake_events (inquiry_id, action, from_s, to_s, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (id, action, from.map(Status::as_str), to.as_str(), now),
    )
    .map(|_| ())
}

/// The newest quote revision: (id, rev, snapshot JSON, expires ms). The total lives in
/// the snapshot (and in `total_cents`, for queries).
pub(crate) type QuoteRow = (Ulid, i64, String, i64);

pub(crate) fn latest_quote(t: &Conn<'_>, id: Ulid) -> lilith_store::Result<Option<QuoteRow>> {
    t.opt(
        "SELECT id, rev, snapshot, expires_ms FROM intake_quotes
         WHERE inquiry_id = ?1 ORDER BY rev DESC LIMIT 1",
        [id],
    )
}
