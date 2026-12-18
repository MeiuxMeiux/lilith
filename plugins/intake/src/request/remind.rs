//! Reminders (BK-08), the store half: what is due now (the nearest open reminder window
//! of each live booking, and "your hold ran out" for holds that expired in the last day),
//! the claim that makes each notice go out once, and the owner's digest rows for a day.
//! The host renders with [`crate::engine::remind`] and mails; nothing here sends.

use super::model::Request;
use super::read::{parse, ROW};
use super::tx::LIVE;
use crate::engine::remind::{due, DigestItem};
use crate::error::Result;
use crate::intake::Intake;

const HOUR_MS: i64 = 3_600_000;
const SCAN: i64 = 500;

/// One notice to mail: `kind` "remind" (with `hours`) or "expired" (hours 0).
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub kind: &'static str,
    pub hours: u32,
    pub request: Request,
}

impl Intake {
    /// Everything due at `now` for reminder windows `hours` (holds expire first).
    pub fn reminders_due(&self, hours: &[u32]) -> Result<Vec<Notice>> {
        self.expire_holds()?;
        let now = self.now();
        let max = i64::from(hours.iter().copied().max().unwrap_or(0));
        let live = LIVE.replace("?NOW", "?1");
        let soon = format!(
            "{ROW} WHERE {live} AND start_ms > ?1 AND start_ms <= ?2 ORDER BY start_ms LIMIT {SCAN}"
        );
        let gone = format!(
            "{ROW} WHERE status = 'expired' AND id IN (SELECT request_id FROM intake_request_log
             WHERE action = 'expire' AND at_ms >= ?1) AND id NOT IN (SELECT request_id
             FROM intake_reminders WHERE kind = 'expired') ORDER BY start_ms LIMIT {SCAN}"
        );
        let (soon, sent, gone) = self.store.read(|t| {
            let soon = t.all::<(String,)>(&soon, (now, now + max * HOUR_MS))?;
            let sent = t.all::<(String, i64)>(
                "SELECT request_id, hours FROM intake_reminders WHERE kind = 'remind'
                 AND at_ms >= ?1",
                [now - max * HOUR_MS],
            )?;
            let gone = t.all::<(String,)>(&gone, [now - 24 * HOUR_MS])?;
            Ok((soon, sent, gone))
        })?;
        let mut out = Vec::new();
        for r in parse::<Request>(soon)? {
            let mine: Vec<u32> = sent
                .iter()
                .filter(|(id, _)| *id == r.id)
                .filter_map(|(_, h)| u32::try_from(*h).ok())
                .collect();
            if let Some(h) = due(r.start_ms, hours, now, &mine) {
                out.push(Notice {
                    kind: "remind",
                    hours: h,
                    request: r,
                });
            }
        }
        for r in parse::<Request>(gone)? {
            out.push(Notice {
                kind: "expired",
                hours: 0,
                request: r,
            });
        }
        Ok(out)
    }

    /// Claim a notice before mailing it: true once, false if it already went out.
    pub fn mark_reminded(&self, n: &Notice) -> Result<bool> {
        let now = self.now();
        let k = self.store.write(|t| {
            t.execute(
                "INSERT INTO intake_reminders (request_id, kind, hours, at_ms)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (request_id, kind, hours) DO NOTHING",
                (&n.request.id, n.kind, i64::from(n.hours), now),
            )
        })?;
        Ok(k == 1)
    }

    /// The owner's digest rows for owner-local `day`: new, held and accepted requests.
    pub fn digest_items(&self, day: &str) -> Result<Vec<DigestItem>> {
        let sql = format!(
            "{ROW} WHERE day = ?1 AND status IN ('new', 'held', 'accepted')
             ORDER BY start_ms LIMIT {SCAN}"
        );
        let rows = parse::<Request>(self.store.read(|t| t.all::<(String,)>(&sql, [day]))?)?;
        Ok(rows
            .into_iter()
            .map(|r| DigestItem {
                start_ms: r.start_ms,
                name: r.name,
                status: r.status,
            })
            .collect())
    }
}
