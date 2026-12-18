//! Venues: a name, city, address and link shared by many events.

use rusqlite::Row;
use serde::{Deserialize, Serialize};

use lilith_store::Ulid;
use serde_json::json;

use crate::model::MAX_TEXT;
use crate::service::{audit, MAX_LIST};
use crate::{Error, Events, Result};

/// One stored venue (public: none of it is private).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Venue {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub url: String,
}

pub const COLS: &str = "id, name, city, address, url";

impl lilith_store::FromRow for Venue {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            name: r.get(1)?,
            city: r.get(2)?,
            address: r.get(3)?,
            url: r.get(4)?,
        })
    }
}

impl Venue {
    /// Refuse blank names, overlong or control text, and non-https links.
    pub fn check(&self) -> Result<()> {
        let bad = |s: &str| s.chars().count() > MAX_TEXT || s.chars().any(char::is_control);
        let fields = [&self.name, &self.city, &self.address, &self.url];
        if self.name.trim().is_empty() || fields.iter().any(|s| bad(s)) {
            return Err(Error::Bad("venue text"));
        }
        if !self.url.is_empty() && !self.url.starts_with("https://") {
            return Err(Error::Bad("venue url must be https"));
        }
        Ok(())
    }
}

impl Events {
    /// Every venue, by name.
    pub fn venues(&self) -> Result<Vec<Venue>> {
        let q = format!(
            "SELECT {} FROM events_venues ORDER BY name LIMIT {MAX_LIST}",
            COLS
        );
        Ok(self.store.read(|c| c.all(&q, ()))?)
    }

    pub(crate) fn venue(&self, id: &str) -> Result<Option<Venue>> {
        let q = format!("SELECT {} FROM events_venues WHERE id = ?1", COLS);
        Ok(self.store.read(|c| c.opt(&q, [id]))?)
    }

    /// Create a venue; its new id.
    pub fn add_venue(&self, actor: &str, v: &Venue) -> Result<String> {
        v.check()?;
        let (id, at) = (Ulid::new().to_string(), self.now());
        Ok(self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO events_venues (id, name, city, address, url, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                (id.as_str(), &v.name, &v.city, &v.address, &v.url, at),
            )?;
            Ok((
                id.clone(),
                audit(actor, "events.venue.create", &id, json!({ "name": v.name })),
            ))
        })?)
    }

    /// Edit a venue in place (every event that uses it follows); false when unknown.
    pub fn update_venue(&self, actor: &str, id: &str, v: &Venue) -> Result<bool> {
        v.check()?;
        let at = self.now();
        Ok(self.store.write_audited(|c| {
            let n = c.execute(
                "UPDATE events_venues SET name = ?2, city = ?3, address = ?4, url = ?5, \
                 updated_at = ?6 WHERE id = ?1",
                (id, &v.name, &v.city, &v.address, &v.url, at),
            )?;
            let ev =
                (n > 0).then(|| audit(actor, "events.venue.update", id, json!({ "name": v.name })));
            Ok((n > 0, ev.flatten()))
        })?)
    }
}
