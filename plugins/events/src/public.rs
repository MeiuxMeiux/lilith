//! The public view of an event and the upcoming/past split. A draft, a non-public row
//! and a `private` kind never become a [`Public`]; private notes have no field here.

use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::Serialize;

use crate::model::{Event, Kind, Status};
use crate::venue::Venue;

/// What the public outputs (list JSON, ICS, JSON-LD, blocks) may show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Public {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub tz: String,
    /// Start in the event's own zone: `YYYY-MM-DD` and `HH:MM`.
    pub date: String,
    pub time: String,
    pub venue: Option<Venue>,
    pub city: String,
    pub ticket_url: String,
    pub flyer_media_id: String,
    /// Shown struck through, never hidden.
    pub cancelled: bool,
    /// Last moment the event counts as upcoming (see [`cutoff`]).
    pub until: i64,
    #[serde(skip)]
    pub marked_past: bool,
    pub updated_at: i64,
}

/// The public view, or `None` for anything that must stay off the site.
pub fn view(e: &Event, venues: &[Venue]) -> Option<Public> {
    if !e.public || e.status == Status::Draft || e.kind == Kind::Private {
        return None;
    }
    let tz = TimeZone::get(&e.tz).unwrap_or(TimeZone::UTC);
    let at = Timestamp::from_millisecond(e.starts_at).ok()?.to_zoned(tz);
    Some(Public {
        id: e.id.clone(),
        title: e.title.clone(),
        kind: e.kind,
        starts_at: e.starts_at,
        ends_at: e.ends_at,
        tz: e.tz.clone(),
        date: at.strftime("%Y-%m-%d").to_string(),
        time: at.strftime("%H:%M").to_string(),
        venue: e
            .venue_id
            .as_ref()
            .and_then(|v| venues.iter().find(|x| &x.id == v).cloned()),
        city: e.city.clone(),
        ticket_url: e.ticket_url.clone(),
        flyer_media_id: e.flyer_media_id.clone(),
        cancelled: e.status == Status::Cancelled,
        until: cutoff(e),
        marked_past: e.status == Status::Past,
        updated_at: e.updated_at,
    })
}

/// An event stays upcoming until it ends; with no end, until the end of its start day
/// in its own zone (a 23:00 set in Berlin is still "tonight" at 01:00 UTC).
pub fn cutoff(e: &Event) -> i64 {
    if let Some(end) = e.ends_at {
        return end;
    }
    let tz = TimeZone::get(&e.tz).unwrap_or(TimeZone::UTC);
    let day_end = Timestamp::from_millisecond(e.starts_at)
        .ok()
        .and_then(|t| t.to_zoned(tz.clone()).date().tomorrow().ok())
        .and_then(|d| d.to_zoned(tz).ok())
        .map(|z| z.timestamp().as_millisecond() - 1);
    day_end.unwrap_or(e.starts_at)
}

/// Is this event past at `now`?
pub fn is_past(p: &Public, now: i64) -> bool {
    p.marked_past || p.until < now
}

/// Split into (upcoming soonest first, past newest first).
pub fn split(all: Vec<Public>, now: i64) -> (Vec<Public>, Vec<Public>) {
    let (past, mut up): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| is_past(p, now));
    up.sort_by_key(|p| p.starts_at);
    let mut past = past;
    past.sort_by_key(|p| std::cmp::Reverse(p.starts_at));
    (up, past)
}
