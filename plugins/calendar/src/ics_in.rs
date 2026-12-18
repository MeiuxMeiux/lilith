//! The ics-in provider ([`IcsIn`]) and its banner state. Health is data only: a
//! failing import never refuses a booking decision.

use crate::error::{CalError, Result};
use crate::provider::{CalendarProvider, Entry, Health, Span};
use crate::source::ICS_IN;
use crate::store::Calendar;
use crate::sync::STALE_MS;

impl Calendar {
    /// Banner state for ics-in.
    pub fn import_health(&self) -> Result<Health> {
        if self.import_sealed()?.is_none() {
            return Ok(Health::Off);
        }
        let (_, good, err, _) = self.state()?;
        let error = if err.is_empty() {
            "no recent sync".to_string()
        } else {
            err
        };
        Ok(match good {
            0 => Health::Failing { error },
            g if self.now() - g > STALE_MS => Health::Stale {
                last_good_ms: g,
                error,
            },
            g => Health::Ok { last_good_ms: g },
        })
    }
}

/// ics-in: busy time from the imported address; it never writes.
#[derive(Clone)]
#[allow(missing_debug_implementations)]
pub struct IcsIn(pub Calendar);

impl CalendarProvider for IcsIn {
    fn id(&self) -> &str {
        ICS_IN
    }
    fn busy(&self, range: Span) -> Result<Vec<Span>> {
        self.0.busy_in(range)
    }
    fn upsert(&self, _entry: &Entry) -> Result<String> {
        Err(CalError::Unsupported("writing"))
    }
    fn remove(&self, _remote_id: &str) -> Result<()> {
        Err(CalError::Unsupported("writing"))
    }
    fn health(&self) -> Health {
        self.0.import_health().unwrap_or(Health::Failing {
            error: "store".into(),
        })
    }
}
