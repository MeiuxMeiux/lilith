//! The ics-out side: render booked entries as the private feed, and the [`IcsOut`]
//! provider over them. Removing cancels (higher SEQUENCE), never deletes.

use crate::error::{CalError, Result};
use crate::ics::{self, FeedEvent, FeedMeta};
use crate::provider::{CalendarProvider, Entry, Health, Span};
use crate::store::{Calendar, FEED_PAST_MS};

#[derive(serde::Deserialize)]
struct Row {
    uid: String,
    s: i64,
    e: i64,
    summary: String,
    place: String,
    contact: String,
    st: String,
    seq: i64,
}

impl Calendar {
    /// Entries ending after now - [`FEED_PAST_MS`], as an ICS calendar.
    pub fn render(&self) -> Result<String> {
        let now = self.now();
        let sql = "SELECT json_object('uid', uid, 's', start_ms, 'e', end_ms, 'summary', summary,
            'place', place, 'contact', contact, 'st', status, 'seq', seq)
            FROM calendar_entries WHERE end_ms > ?1 ORDER BY start_ms, uid";
        let rows = self
            .store
            .read(|t| t.all::<(String,)>(sql, [now - FEED_PAST_MS]))?;
        let mut events = Vec::with_capacity(rows.len());
        for (j,) in rows {
            let r: Row = serde_json::from_str(&j).map_err(|e| CalError::Invalid(e.to_string()))?;
            events.push(FeedEvent {
                uid: r.uid,
                span: Span {
                    start_ms: r.s,
                    end_ms: r.e,
                },
                summary: r.summary,
                place: r.place,
                contact: r.contact,
                cancelled: r.st == "cancelled",
                seq: r.seq,
            });
        }
        let (product, domain) = self.names();
        let m = FeedMeta {
            product,
            domain,
            now_ms: now,
        };
        Ok(ics::calendar(&m, &events))
    }
}

/// ics-out: writes entries to the private feed; it has no busy time of its own.
#[derive(Clone)]
#[allow(missing_debug_implementations)]
pub struct IcsOut(pub Calendar);

impl CalendarProvider for IcsOut {
    fn id(&self) -> &str {
        "ics-out"
    }
    fn busy(&self, _range: Span) -> Result<Vec<Span>> {
        Ok(Vec::new())
    }
    fn upsert(&self, entry: &Entry) -> Result<String> {
        self.0.upsert_entry(entry)?;
        Ok(entry.uid.clone())
    }
    fn remove(&self, remote_id: &str) -> Result<()> {
        self.0.cancel_entry(remote_id)
    }
    fn health(&self) -> Health {
        Health::Ok {
            last_good_ms: self.0.now(),
        }
    }
}
