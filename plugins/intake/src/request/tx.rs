//! Row helpers inside a caller's write transaction: the hold expiry sweep, the busy
//! checks (overlap with buffer, day cap) and the log row that doubles as the outbox.

use lilith_store::Conn;

use super::model::{ReqAction, ReqStatus};

/// "Taken" means accepted, or held with time left at `now`.
pub(crate) const LIVE: &str = "(status = 'accepted' OR (status = 'held' AND hold_until_ms > ?NOW))";

fn live(sql: &str) -> String {
    sql.replace("?LIVE", &LIVE.replace("?NOW", "?1"))
}

/// One log row: who did what, from where to where, override flag and note.
#[allow(clippy::too_many_arguments)]
pub(crate) fn log(
    t: &Conn<'_>,
    id: &str,
    action: &str,
    from: Option<ReqStatus>,
    to: ReqStatus,
    actor: &str,
    note: &str,
    override_ok: bool,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO intake_request_log
         (request_id, action, from_s, to_s, actor, note, override_ok, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            id,
            action,
            from.map(ReqStatus::as_str),
            to.as_str(),
            actor,
            note,
            override_ok,
            now,
        ),
    )
    .map(|_| ())
}

/// Every hold whose time ran out at `now` becomes expired (logged as the system).
pub(crate) fn expire_due(t: &Conn<'_>, now: i64) -> lilith_store::Result<usize> {
    let due = t.all::<(String,)>(
        "SELECT id FROM intake_requests WHERE status = 'held' AND hold_until_ms <= ?1",
        [now],
    )?;
    for (id,) in &due {
        t.execute(
            "UPDATE intake_requests SET status = 'expired', hold_until_ms = 0, updated_ms = ?2
             WHERE id = ?1",
            (id, now),
        )?;
        let (h, e) = (ReqStatus::Held, ReqStatus::Expired);
        log(
            t,
            id,
            ReqAction::Expire.as_str(),
            Some(h),
            e,
            "system",
            "",
            false,
            now,
        )?;
    }
    Ok(due.len())
}

/// Does `[start - buffer, end + buffer)` touch a live request (other than `skip`) or a
/// booked slot?
pub(crate) fn clash(
    t: &Conn<'_>,
    now: i64,
    (start, end): (i64, i64),
    buffer: i64,
    skip: &str,
) -> lilith_store::Result<bool> {
    let (a, b) = (start.saturating_sub(buffer), end.saturating_add(buffer));
    let sql = live(
        "SELECT COUNT(*) FROM intake_requests WHERE ?LIVE AND id <> ?4
         AND start_ms < ?3 AND ?2 < end_ms",
    );
    let (n,) = t.one::<(i64,)>(&sql, (now, a, b, skip))?;
    let (m,) = t.one::<(i64,)>(
        "SELECT COUNT(*) FROM intake_bookings WHERE start_ms < ?2 AND ?1 < end_ms",
        (a, b),
    )?;
    Ok(n + m > 0)
}

/// Live requests (other than `skip`) on the owner-local `day`.
pub(crate) fn on_day(t: &Conn<'_>, now: i64, day: &str, skip: &str) -> lilith_store::Result<i64> {
    let sql = live("SELECT COUNT(*) FROM intake_requests WHERE ?LIVE AND day = ?2 AND id <> ?3");
    Ok(t.one::<(i64,)>(&sql, (now, day, skip))?.0)
}
