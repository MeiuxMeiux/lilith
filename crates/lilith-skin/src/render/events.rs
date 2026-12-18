//! Event lists (DS-10): `next_event` (one card) and `events_list` (upcoming or past,
//! optionally one kind). The content block lowers to an [`EventList`] with no items; the
//! host fills `items` from the events plugin's public view before render. Cancelled
//! events stay listed, struck through. Each upcoming card carries its schema.org
//! `MusicEvent` JSON-LD as a data block (`<` escaped, never executed).
use serde::{Deserialize, Serialize};

use super::url::{esc, safe_href};

/// Most cards in one list; longest text field shown.
pub const MAX_EVENTS: usize = 50;
const MAX_TEXT: usize = 300;

/// Which events a list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The single soonest upcoming event.
    Next,
    #[default]
    Upcoming,
    Past,
}

/// One public event, already shaped by the host (local date and time in its zone).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventCard {
    pub title: String,
    /// `YYYY-MM-DD` and `HH:MM` in the event's own zone; `at` is RFC 3339 UTC.
    pub date: String,
    pub time: String,
    pub at: String,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub ticket_url: Option<String>,
    /// Same-site path of its ICS file (`/p/events/<id>.ics`).
    pub ics: String,
    #[serde(default)]
    pub cancelled: bool,
    /// Serialized JSON-LD for this event, if any.
    #[serde(default)]
    pub jsonld: Option<String>,
}

/// The list block. `event_kind` filters (gig, radio, residency; not `kind`, the block
/// tag); `items` come from the host, already filtered and in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EventList {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub event_kind: Option<String>,
    #[serde(default)]
    pub limit: Option<u8>,
    #[serde(default)]
    pub items: Vec<EventCard>,
}

fn short(s: &str) -> bool {
    s.chars().count() <= MAX_TEXT
}

impl EventCard {
    fn ok(&self) -> bool {
        short(&self.title) && short(&self.place) && self.ics.starts_with("/p/events/")
    }

    fn html(&self) -> String {
        let title = match self.cancelled {
            true => format!(
                "<s>{}</s> <em class=\"li-event-off\">Cancelled</em>",
                esc(&self.title)
            ),
            false => esc(&self.title),
        };
        let place = match self.place.is_empty() {
            true => String::new(),
            false => format!("<span class=\"li-event-place\">{}</span>", esc(&self.place)),
        };
        let ticket = match self.ticket_url.as_deref().and_then(safe_href) {
            Some(h) if !self.cancelled => format!(
                "<a class=\"li-event-tix\" href=\"{}\" rel=\"noopener\">Tickets</a>",
                esc(&h)
            ),
            _ => String::new(),
        };
        let ld = match &self.jsonld {
            Some(j) if !self.cancelled || j.contains("EventCancelled") => format!(
                "<script type=\"application/ld+json\">{}</script>",
                j.replace('<', "\\u003c")
            ),
            _ => String::new(),
        };
        let cls = if self.cancelled {
            "li-event li-event--cancelled"
        } else {
            "li-event"
        };
        format!(
            "<li class=\"{cls}\" data-reveal><time datetime=\"{}\">{} {}</time> <strong>{title}</strong> \
             {place} {ticket} <a class=\"li-event-ics\" href=\"{}\">Add to calendar</a>{ld}</li>",
            esc(&self.at),
            esc(&self.date),
            esc(&self.time),
            esc(&self.ics),
        )
    }
}

impl EventList {
    /// The cards this list shows (mode `next` keeps one; `limit` caps the rest).
    pub fn shown(&self) -> impl Iterator<Item = &EventCard> {
        let cap = match self.mode {
            Mode::Next => 1,
            _ => usize::from(self.limit.unwrap_or(MAX_EVENTS as u8)).min(MAX_EVENTS),
        };
        self.items.iter().filter(|c| c.ok()).take(cap)
    }

    /// The section markup; an empty list says so instead of vanishing.
    pub fn html(&self) -> String {
        let head = match &self.title {
            Some(t) if short(t) => format!("<h2>{}</h2>", esc(t)),
            _ => String::new(),
        };
        let cards: String = self.shown().map(EventCard::html).collect();
        let body = match (cards.is_empty(), self.mode) {
            (false, _) => format!("<ol class=\"li-events-list\">{cards}</ol>"),
            (true, Mode::Past) => "<p class=\"li-events-none\">No past dates yet.</p>".into(),
            (true, _) => "<p class=\"li-events-none\">No dates announced yet.</p>".into(),
        };
        let mode = match self.mode {
            Mode::Next => "next",
            Mode::Upcoming => "upcoming",
            Mode::Past => "past",
        };
        format!("<section class=\"li-events\" data-mode=\"{mode}\">{head}{body}</section>")
    }
}
