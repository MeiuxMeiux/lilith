//! Event and venue shapes: the stored row ([`Event`], admin only: it carries the private
//! notes), the public view ([`Public`], no notes, never a draft) and validated input.

use rusqlite::Row;
use serde::{Deserialize, Serialize};

pub use crate::input::{Input, MAX_NOTES, MAX_TEXT};

/// What kind of date this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Gig,
    Radio,
    Residency,
    Private,
}

/// Where an event is in its life. Only `announced` and `cancelled` are ever public.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Announced,
    Cancelled,
    Past,
}

macro_rules! names {
    ($t:ty, $($v:ident = $s:literal),+) => {
        impl $t {
            pub fn as_str(self) -> &'static str { match self { $(Self::$v => $s),+ } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($s => Some(Self::$v),)+ _ => None } }
        }
    };
}
names!(
    Kind,
    Gig = "gig",
    Radio = "radio",
    Residency = "residency",
    Private = "private"
);
names!(
    Status,
    Draft = "draft",
    Announced = "announced",
    Cancelled = "cancelled",
    Past = "past"
);

/// One stored event (admin view; `notes_private` never leaves the admin routes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub tz: String,
    pub venue_id: Option<String>,
    pub city: String,
    pub ticket_url: String,
    pub flyer_media_id: String,
    pub status: Status,
    pub public: bool,
    pub notes_private: String,
    pub updated_at: i64,
}

/// Column list matching [`Event::from_row`].
pub const COLS: &str = "id, title, kind, starts_at, ends_at, tz, venue_id, city, ticket_url, \
                        flyer_media_id, status, public, notes_private, updated_at";

impl lilith_store::FromRow for Event {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let (kind, status): (String, String) = (r.get(2)?, r.get(10)?);
        Ok(Self {
            id: r.get(0)?,
            title: r.get(1)?,
            // CHECK constraints keep both in their sets; the fallbacks are the safe side.
            kind: Kind::parse(&kind).unwrap_or(Kind::Private),
            starts_at: r.get(3)?,
            ends_at: r.get(4)?,
            tz: r.get(5)?,
            venue_id: r.get(6)?,
            city: r.get(7)?,
            ticket_url: r.get(8)?,
            flyer_media_id: r.get(9)?,
            status: Status::parse(&status).unwrap_or(Status::Draft),
            public: r.get::<_, i64>(11)? == 1,
            notes_private: r.get(12)?,
            updated_at: r.get(13)?,
        })
    }
}
