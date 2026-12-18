//! [`Google`]: the [`CalendarProvider`] over a [`Calendar`], a [`Wire`] and a [`Keep`].
//! Busy time is freebusy minus our own events; every read records the outcome in
//! `calendar_sync` (source `google`) for the banner. Health is data, never a gate.

use std::sync::Arc;

use super::{Keep, Wire, GOOGLE};
use crate::error::{CalError, Result};
use crate::provider::{CalendarProvider, Entry, Health, Span};
use crate::store::Calendar;
use crate::sync::STALE_MS;

/// The google provider.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds ports
pub struct Google {
    pub cal: Calendar,
    pub wire: Arc<dyn Wire>,
    pub keep: Arc<dyn Keep>,
}

impl Google {
    fn record(&self, err: &str) -> Result<()> {
        let now = self.cal.now();
        let good = if err.is_empty() { now } else { 0 };
        let sql = "INSERT INTO calendar_sync (source, last_try_ms, last_good_ms, last_error)
            VALUES (?1, ?2, ?3, ?4) ON CONFLICT (source) DO UPDATE SET last_try_ms = ?2,
            last_good_ms = max(last_good_ms, ?3), last_error = ?4";
        self.cal
            .store
            .write(|t| t.execute(sql, (GOOGLE, now, good, err)))?;
        Ok(())
    }
}

impl CalendarProvider for Google {
    fn id(&self) -> &str {
        GOOGLE
    }
    fn busy(&self, range: Span) -> Result<Vec<Span>> {
        match self.cal.g_freebusy(&*self.wire, &*self.keep, range) {
            Ok(spans) => {
                self.record("")?;
                let own = self.cal.g_own()?;
                Ok(spans.into_iter().filter(|s| !own.contains(s)).collect())
            }
            Err(e) => {
                self.record(&e.to_string())?;
                Err(e)
            }
        }
    }
    fn upsert(&self, entry: &Entry) -> Result<String> {
        self.cal.google_write(&*self.wire, &*self.keep, entry)
    }
    fn remove(&self, remote_id: &str) -> Result<()> {
        match self.cal.g_uid_of(remote_id)? {
            Some(uid) => self.cal.google_drop(&*self.wire, &*self.keep, &uid),
            None => Ok(()),
        }
    }
    fn health(&self) -> Health {
        let conf = match self.cal.g_conf() {
            Ok(c) => c,
            Err(e) => {
                return Health::Failing {
                    error: e.to_string(),
                }
            }
        };
        if conf.refresh_name.is_empty() {
            return Health::Off;
        }
        let sql = "SELECT last_good_ms, last_error FROM calendar_sync WHERE source = ?1";
        let row = self
            .cal
            .store
            .read(|t| t.opt::<(i64, String)>(sql, [GOOGLE]));
        let (good, err) = match row {
            Ok(r) => r.unwrap_or((0, String::new())),
            Err(e) => {
                return Health::Failing {
                    error: CalError::from(e).to_string(),
                }
            }
        };
        let err = if conf.last_error.is_empty() {
            err
        } else {
            conf.last_error
        };
        match (good, err.is_empty()) {
            (0, true) => Health::Failing {
                error: "not synced yet".into(),
            },
            (0, false) => Health::Failing { error: err },
            (g, true) if self.cal.now() - g <= STALE_MS => Health::Ok { last_good_ms: g },
            (g, _) => Health::Stale {
                last_good_ms: g,
                error: if err.is_empty() { "stale".into() } else { err },
            },
        }
    }
}
