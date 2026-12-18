//! Reminders (`mail.notify.remind`): before each booking starts, one message per
//! configured offset (default 48 h and 2 h). The job may run at any cadence and restart
//! freely: each (booking, offset, user) key is decided once. When several offsets are due
//! at once (the job was down), only the nearest is sent; the others are logged superseded.

use lilith_sdk::caps::{CapError, Ctx};

use super::deliver::{key, notify_all, Notice, Recipient, Tally};
use super::{log, Kind};
use crate::lists::Sealer;

const HOUR_MS: i64 = 3600 * 1000;

/// Reminder offsets in hours before the start, from settings. Default `[48, 2]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offsets(pub Vec<i64>);

impl Default for Offsets {
    fn default() -> Self {
        Offsets(vec![48, 2])
    }
}

/// One upcoming booking. `body` is the host-written text (time, meeting point, what
/// to bring, requirements still missing).
#[derive(Debug, Clone)]
pub struct Upcoming {
    pub booking: String,
    pub start_ms: i64,
    pub subject: String,
    pub body: String,
    pub to: Vec<Recipient>,
}

/// The reference for (booking, offset): `<booking>:T-<h>h`.
pub fn reference(booking: &str, hours: i64) -> String {
    format!("{booking}:T-{hours}h")
}

/// Offsets due at `now` for a start time, nearest first.
pub fn due(offsets: &Offsets, start_ms: i64, now_ms: i64) -> Vec<i64> {
    let mut d: Vec<i64> = offsets
        .0
        .iter()
        .copied()
        .filter(|h| *h > 0 && now_ms < start_ms && now_ms >= start_ms - h * HOUR_MS)
        .collect();
    d.sort_unstable();
    d.dedup();
    d
}

/// Queue every reminder due at `now_ms`.
pub fn run<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    from: &str,
    offsets: &Offsets,
    upcoming: &[Upcoming],
    now_ms: i64,
) -> Result<Tally, CapError> {
    let mut t = Tally::default();
    for b in upcoming {
        let due = due(offsets, b.start_ms, now_ms);
        let Some((&nearest, older)) = due.split_first() else {
            continue;
        };
        for h in older {
            let r = reference(&b.booking, *h);
            for p in &b.to {
                let k = key(Kind::Reminder, &r, &p.user);
                log::record(
                    ctx,
                    &k,
                    (Kind::Reminder, &p.user),
                    None,
                    Some(log::SUPERSEDED),
                    now_ms,
                )?;
            }
        }
        let n = Notice {
            kind: Kind::Reminder,
            reference: reference(&b.booking, nearest),
            subject: b.subject.clone(),
            text: b.body.clone(),
            html: None,
        };
        let one = notify_all(ctx, s, from, &n, &b.to, now_ms)?;
        t.queued += one.queued;
        t.off += one.off;
        t.repeat += one.repeat;
    }
    Ok(t)
}
