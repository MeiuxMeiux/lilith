//! Validated admin input for create and update.

use jiff::tz::TimeZone;
use serde::Deserialize;

use crate::model::{Kind, Status};
use crate::{Error, Result};

/// Admin input for create and update (every field set; update replaces the row).
#[derive(Debug, Clone, Deserialize)]
pub struct Input {
    pub title: String,
    pub kind: Kind,
    pub starts_at: i64,
    #[serde(default)]
    pub ends_at: Option<i64>,
    pub tz: String,
    #[serde(default)]
    pub venue_id: Option<String>,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub ticket_url: String,
    #[serde(default)]
    pub flyer_media_id: String,
    #[serde(default = "draft")]
    pub status: Status,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub notes_private: String,
}

fn draft() -> Status {
    Status::Draft
}

/// Longest title, city or ticket URL; longest private note.
pub const MAX_TEXT: usize = 300;
pub const MAX_NOTES: usize = 8000;

impl Input {
    /// Refuse what the public outputs could not carry safely.
    pub fn check(&self) -> Result<()> {
        let t = self.title.trim();
        let long = |s: &str| s.chars().count() > MAX_TEXT;
        let ctl = |s: &str| s.chars().any(char::is_control);
        if t.is_empty() || long(t) || ctl(t) || long(&self.city) || ctl(&self.city) {
            return Err(Error::Bad("title or city"));
        }
        if self.notes_private.chars().count() > MAX_NOTES {
            return Err(Error::Bad("notes too long"));
        }
        if self.ends_at.is_some_and(|e| e < self.starts_at) || self.starts_at < 0 {
            return Err(Error::Bad("times"));
        }
        if TimeZone::get(&self.tz).is_err() {
            return Err(Error::Bad("tz"));
        }
        let url = &self.ticket_url;
        if !url.is_empty() && (!url.starts_with("https://") || long(url) || ctl(url)) {
            return Err(Error::Bad("ticket_url must be https"));
        }
        if !self
            .flyer_media_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric())
        {
            return Err(Error::Bad("flyer_media_id"));
        }
        Ok(())
    }
}
