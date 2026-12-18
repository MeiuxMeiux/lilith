//! The ics-in sync: due every [`SYNC_EVERY_MS`] (the host ticks each minute), fetch the
//! sealed address through egress, keep start/end only as a new generation, record the
//! outcome for the admin banner. A failure keeps the last good copy and never blocks a
//! booking decision: [`crate::IcsIn`] answers from whatever is stored.

use jiff::tz::TimeZone;

use crate::error::Result;
use crate::parse;
use crate::provider::Span;
use crate::source::{Fetch, Seal, ICS_IN};
use crate::store::Calendar;

pub const SYNC_EVERY_MS: i64 = 10 * 60_000;
/// The good copy is stale after three missed periods (shown, still used).
pub const STALE_MS: i64 = 3 * SYNC_EVERY_MS;
/// Imported window: a day back, about 13 months ahead.
const BACK_MS: i64 = 86_400_000;
const AHEAD_MS: i64 = 400 * 86_400_000;

/// What one sync call did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Synced {
    Off,
    NotDue,
    Stored(usize),
    Failed(String),
}

pub(crate) type State = (i64, i64, String, i64);

impl Calendar {
    pub(crate) fn state(&self) -> Result<State> {
        let sql = "SELECT last_try_ms, last_good_ms, last_error, gen FROM calendar_sync
            WHERE source = ?1";
        let row = self.store.read(|t| t.opt::<State>(sql, [ICS_IN]))?;
        Ok(row.unwrap_or((0, 0, String::new(), 0)))
    }

    fn record(&self, error: &str) -> Result<()> {
        let sql = "INSERT INTO calendar_sync (source, last_try_ms, last_error) VALUES (?1, ?2, ?3)
            ON CONFLICT (source) DO UPDATE SET last_try_ms = ?2, last_error = ?3";
        self.store
            .write(|t| t.execute(sql, (ICS_IN, self.now(), error)))?;
        Ok(())
    }

    /// Sync ics-in when due. Floating times read in `tz` (the owner's zone).
    pub fn sync(&self, fetch: &dyn Fetch, seal: &dyn Seal, tz: &TimeZone) -> Result<Synced> {
        let Some(sealed) = self.import_sealed()? else {
            return Ok(Synced::Off);
        };
        let now = self.now();
        let (last_try, _, _, gen) = self.state()?;
        if last_try > 0 && now - last_try < SYNC_EVERY_MS {
            return Ok(Synced::NotDue);
        }
        let url = match seal.open(&sealed).map(String::from_utf8) {
            Ok(Ok(u)) => u,
            _ => {
                return self
                    .record("address unreadable")
                    .map(|()| Synced::Failed("seal".into()))
            }
        };
        let body = match fetch.get(&url) {
            Ok(b) => b,
            Err(f) => {
                return self
                    .record(&f.to_string())
                    .map(|()| Synced::Failed(f.to_string()))
            }
        };
        let window = Span {
            start_ms: now - BACK_MS,
            end_ms: now + AHEAD_MS,
        };
        let spans = parse::busy(&body, tz, window);
        let next = gen + 1;
        self.store.write(|t| {
            let add = "INSERT INTO calendar_busy (source, gen, start_ms, end_ms) VALUES (?1, ?2, ?3, ?4)";
            for s in &spans {
                t.execute(add, (ICS_IN, next, s.start_ms, s.end_ms))?;
            }
            let st = "INSERT INTO calendar_sync (source, last_try_ms, last_good_ms, last_error, gen, count)
                VALUES (?1, ?2, ?2, '', ?3, ?4) ON CONFLICT (source) DO UPDATE SET
                last_try_ms = ?2, last_good_ms = ?2, last_error = '', gen = ?3, count = ?4";
            t.execute(st, (ICS_IN, now, next, spans.len() as i64))?;
            // Derived cache only: older generations of imported spans are pruned.
            let old = "DELETE FROM calendar_busy WHERE source = ?1 AND gen < ?2";
            t.execute(old, (ICS_IN, next))
        })?;
        Ok(Synced::Stored(spans.len()))
    }

    /// Stored busy spans overlapping `range` (none once the import is cleared).
    pub fn busy_in(&self, range: Span) -> Result<Vec<Span>> {
        if self.import_sealed()?.is_none() {
            return Ok(Vec::new());
        }
        let gen = self.state()?.3;
        let sql = "SELECT start_ms, end_ms FROM calendar_busy WHERE source = ?1 AND gen = ?2
            AND start_ms < ?4 AND end_ms > ?3 ORDER BY start_ms";
        let args = (ICS_IN, gen, range.start_ms, range.end_ms);
        let rows = self.store.read(|t| t.all::<(i64, i64)>(sql, args))?;
        Ok(rows
            .into_iter()
            .map(|(s, e)| Span {
                start_ms: s,
                end_ms: e,
            })
            .collect())
    }
}
