//! Event list blocks (DS-10): `next_event` (the soonest upcoming card) and `events_list`
//! (`show` = upcoming or past, optionally one `event_kind`). The block stores only the
//! query; it lowers to the skin's [`EventList`] with no items, and the host fills the
//! items from the events plugin's public view at serve time (drafts, private kinds and
//! private notes never reach that view). An unknown kind or a zero/over-cap limit lowers
//! to the placeholder. The filter is `event_kind` because `kind` is the block tag.

use serde::{Deserialize, Serialize};

use lilith_skin::render::{EventList, EventMode, MAX_EVENTS};

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Kinds a block may filter by (`private` never shows, so it is not one).
pub const KINDS: &[&str] = &["gig", "radio", "residency"];

/// Stored shape for both kinds; `show` and `limit` only mean something on `events_list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Events {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<Show>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u8>,
}

/// Which side of now an `events_list` shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    #[default]
    Upcoming,
    Past,
}

impl Events {
    fn ok(&self) -> bool {
        let kind = self
            .event_kind
            .as_deref()
            .is_none_or(|k| KINDS.contains(&k));
        let limit = self
            .limit
            .is_none_or(|n| n > 0 && usize::from(n) <= MAX_EVENTS);
        let title = self.title.as_ref().is_none_or(|t| t.chars().count() <= 300);
        kind && limit && title
    }

    /// The mode this block asks for; `next` wins over any `show`.
    pub fn mode(&self, next: bool) -> EventMode {
        match (next, self.show.unwrap_or_default()) {
            (true, _) => EventMode::Next,
            (false, Show::Upcoming) => EventMode::Upcoming,
            (false, Show::Past) => EventMode::Past,
        }
    }

    /// Lower to an item-less skin list (the host fills it), or the placeholder.
    pub fn lower(self, next: bool) -> S {
        if !self.ok() {
            return S::Paragraph {
                text: PLACEHOLDER.into(),
            };
        }
        S::Events(EventList {
            mode: self.mode(next),
            title: self.title,
            event_kind: self.event_kind,
            limit: self.limit,
            items: Vec::new(),
        })
    }

    /// Search words: the title only (event text is indexed by the events plugin's pages).
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.title.as_deref().into_iter()
    }

    /// Markdown: the title as a heading plus a note; the dates are live data, not content.
    pub fn markdown(self, next: bool) -> String {
        if !self.ok() {
            return PLACEHOLDER.into();
        }
        let what = match self.mode(next) {
            EventMode::Next => "next date",
            EventMode::Upcoming => "upcoming dates",
            EventMode::Past => "past dates",
        };
        let kind = self
            .event_kind
            .as_deref()
            .map(|k| format!(" ({k})"))
            .unwrap_or_default();
        match self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            Some(t) => format!("## {}\n\n_[{what}{kind}]_", md_esc(t)),
            None => format!("_[{what}{kind}]_"),
        }
    }
}
