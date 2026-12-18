//! The events service over a store handle walled to `events_`. Writes are audited (the
//! host sink appends each event in the same transaction).

use std::sync::Arc;

use lilith_store::{AuditEvent, PluginStore, Ulid};
use serde_json::json;

use crate::model::{Event, Input, Status, COLS};
use crate::public::{self, Public};
use crate::{Error, Result};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// Most rows any list returns.
pub const MAX_LIST: i64 = 500;

/// The events service.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Events {
    pub(crate) store: PluginStore,
    pub(crate) now: Clock,
}

pub(crate) fn audit(
    actor: &str,
    action: &str,
    target: &str,
    data: serde_json::Value,
) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: data.to_string(),
    })
}

impl Events {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    /// Now, in epoch milliseconds.
    pub fn now(&self) -> i64 {
        (self.now)()
    }

    /// Every event, newest start first (admin view, notes included).
    pub fn all(&self) -> Result<Vec<Event>> {
        let q = format!("SELECT {COLS} FROM events_items ORDER BY starts_at DESC LIMIT {MAX_LIST}");
        Ok(self.store.read(|c| c.all(&q, ()))?)
    }

    /// One event by id (admin view).
    pub fn get(&self, id: &str) -> Result<Option<Event>> {
        let q = format!("SELECT {COLS} FROM events_items WHERE id = ?1");
        Ok(self.store.read(|c| c.opt(&q, [id]))?)
    }

    fn venue_ok(&self, input: &Input) -> Result<()> {
        match &input.venue_id {
            Some(v) if self.venue(v)?.is_none() => Err(Error::Bad("unknown venue")),
            _ => Ok(()),
        }
    }

    /// Create an event (a draft unless the input says otherwise); its new id.
    pub fn create(&self, actor: &str, input: &Input) -> Result<String> {
        input.check()?;
        self.venue_ok(input)?;
        let (id, at) = (Ulid::new().to_string(), self.now());
        Ok(self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO events_items (id, title, kind, starts_at, created_at, updated_at) \
                 VALUES (?1, '', 'private', 0, ?2, ?2)",
                (id.as_str(), at),
            )?;
            put(c, &id, input, at)?;
            Ok((
                id.clone(),
                audit(actor, "events.create", &id, json!({ "title": input.title })),
            ))
        })?)
    }

    /// Replace an event's fields; false when no such event.
    pub fn update(&self, actor: &str, id: &str, input: &Input) -> Result<bool> {
        input.check()?;
        self.venue_ok(input)?;
        let at = self.now();
        let st = input.status.as_str();
        Ok(self.store.write_audited(|c| {
            let n = put(c, id, input, at)?;
            let ev = (n == 1).then(|| audit(actor, "events.update", id, json!({ "status": st })));
            Ok((n == 1, ev.flatten()))
        })?)
    }

    /// Public events (announced or cancelled, public flag on), soonest first.
    pub fn public(&self) -> Result<Vec<Public>> {
        let q = format!(
            "SELECT {COLS} FROM events_items WHERE public = 1 AND status IN ('announced', \
             'cancelled', 'past') ORDER BY starts_at LIMIT {MAX_LIST}"
        );
        let rows: Vec<Event> = self.store.read(|c| c.all(&q, ()))?;
        let venues = self.venues()?;
        Ok(rows
            .iter()
            .filter_map(|e| public::view(e, &venues))
            .collect())
    }
}

/// Write every input field onto row `id`; rows changed.
fn put(c: &lilith_store::Conn<'_>, id: &str, i: &Input, at: i64) -> lilith_store::Result<usize> {
    let st: Status = i.status;
    c.execute(
        "UPDATE events_items SET title = ?2, kind = ?3, starts_at = ?4, ends_at = ?5, tz = ?6, \
         venue_id = ?7, city = ?8, ticket_url = ?9, flyer_media_id = ?10, status = ?11, \
         public = ?12, notes_private = ?13, updated_at = ?14 WHERE id = ?1",
        rusqlite::params![
            id,
            i.title.trim(),
            i.kind.as_str(),
            i.starts_at,
            i.ends_at,
            i.tz,
            i.venue_id,
            i.city,
            i.ticket_url,
            i.flyer_media_id,
            st.as_str(),
            i64::from(i.public),
            i.notes_private,
            at
        ],
    )
}
