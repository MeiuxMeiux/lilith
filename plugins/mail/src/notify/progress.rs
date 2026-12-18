//! The weekly progress note (`mail.notify.weekly`): an owner writes the text for a week
//! (`YYYY-Www`), the app sends it to staff who want it. No note means nothing is sent.
//! A note can be edited until the job runs; after that each recipient's key is taken.

use lilith_sdk::caps::{CapError, Ctx};

use super::deliver::{key, notify_all, Notice, Recipient, Tally};
use super::{log, Kind};
use crate::lists::Sealer;

/// Permission that writes the note (owner only, like test mode).
pub const PERM: &str = "mail.settings";
/// Longest accepted note, in bytes.
pub const MAX_BODY: usize = 16 * 1024;

/// Why [`write`] refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NotOwner,
    Empty,
    TooLong,
}

/// Write (or replace) the note for `week`. `owner` is the host's live RBAC answer.
pub fn write<H>(
    ctx: &Ctx<'_, H>,
    (author, owner): (&str, bool),
    week: &str,
    body: &str,
    now_ms: i64,
) -> Result<Result<(), Refused>, CapError> {
    if !owner {
        return Ok(Err(Refused::NotOwner));
    }
    let body = body.trim();
    if body.is_empty() {
        return Ok(Err(Refused::Empty));
    }
    if body.len() > MAX_BODY {
        return Ok(Err(Refused::TooLong));
    }
    ctx.execute(
        "INSERT INTO mail_notify_notes (week, author, body, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT (week) DO UPDATE SET author = excluded.author, body = excluded.body,
            updated_ms = excluded.updated_ms",
        &[&week, &author, &body, &now_ms],
    )?;
    Ok(Ok(()))
}

/// The note for `week`, if written.
pub fn note<H>(ctx: &Ctx<'_, H>, week: &str) -> Result<Option<String>, CapError> {
    let rows: Vec<(String,)> = ctx.all(
        "SELECT body FROM mail_notify_notes WHERE week = ?1",
        &[&week],
    )?;
    Ok(rows.into_iter().next().map(|r| r.0))
}

/// Send the note for `week` to every recipient who wants it, once per (week, user).
pub fn send<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    (from, product): (&str, &str),
    week: &str,
    to: &[Recipient],
    now_ms: i64,
) -> Result<Tally, CapError> {
    let Some(body) = note(ctx, week)? else {
        let mut t = Tally::default();
        for r in to {
            let k = key(Kind::ProgressWeekly, week, &r.user);
            if !log::record(
                ctx,
                &k,
                (Kind::ProgressWeekly, &r.user),
                None,
                Some(log::NO_NOTE),
                now_ms,
            )? {
                t.repeat += 1;
            }
        }
        return Ok(t);
    };
    let n = Notice {
        kind: Kind::ProgressWeekly,
        reference: week.into(),
        subject: format!("{product}: progress, week {week}"),
        text: body,
        html: None,
    };
    notify_all(ctx, s, from, &n, to, now_ms)
}
