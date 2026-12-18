//! Item writes: card sync, feature requests, status and visibility changes.
//! Nothing here deletes: a card gone from the folder keeps its row; archive is a status.

use lilith_store::{params, Conn, Ulid};

use super::{Board, Error, Item, Result, COLS};
use crate::card::{Card, Status, MAX_TITLE};

/// Longest request body kept (characters).
pub const MAX_BODY: usize = 4000;

fn vis(public: bool) -> &'static str {
    if public {
        "public"
    } else {
        "private"
    }
}

/// The trimmed title, or why the request is refused.
pub(super) fn checked<'a>(title: &'a str, body: &str, member_id: &str) -> Result<&'a str> {
    let title = title.trim();
    let n = title.chars().count();
    if n == 0 || n > MAX_TITLE || title.chars().any(char::is_control) {
        return Err(Error::Bad("title"));
    }
    if body.chars().count() > MAX_BODY || member_id.is_empty() {
        return Err(Error::Bad("body or member"));
    }
    Ok(title)
}

/// Insert a checked request and its item inside the caller's write; the item id.
pub(super) fn insert(
    c: &Conn<'_>,
    title: &str,
    body: &str,
    member: &str,
    now: i64,
) -> Result<String> {
    let (rid, iid) = (Ulid::new().to_string(), Ulid::new().to_string());
    c.execute(
        "INSERT INTO roadmap_requests (id, title, body, member_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![rid, title, body, member, now],
    )?;
    c.execute(
        "INSERT INTO roadmap_items (id, source, source_key, title, updated_at)
         VALUES (?1, 'request', ?2, ?3, ?4)",
        params![iid, rid, title, now],
    )?;
    Ok(iid)
}

impl Board {
    /// Upsert parsed cards (the card file is the truth for title, status, visibility
    /// and tags). Returns how many rows were inserted or changed.
    pub fn sync_cards(&self, cards: &[Card]) -> Result<usize> {
        let now = (self.clock)();
        self.write(|c| {
            let mut n = 0;
            for card in cards {
                n += c.execute(
                    "INSERT INTO roadmap_items
                     (id, source, source_key, title, status, visibility, tags, updated_at)
                     VALUES (?1, 'card', ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT (source, source_key) DO UPDATE SET
                       title = excluded.title, status = excluded.status,
                       visibility = excluded.visibility, tags = excluded.tags,
                       updated_at = excluded.updated_at
                     WHERE title != excluded.title OR status != excluded.status
                       OR visibility != excluded.visibility OR tags != excluded.tags",
                    params![
                        Ulid::new().to_string(),
                        card.id,
                        card.title,
                        card.status.as_str(),
                        vis(card.public),
                        card.tags.join(","),
                        now
                    ],
                )?;
            }
            Ok(n)
        })
    }

    /// Record a feature request and its (private, later) item; returns the item id.
    pub fn request(&self, title: &str, body: &str, member_id: &str) -> Result<String> {
        let title = checked(title, body, member_id)?;
        let now = (self.clock)();
        self.write(|c| insert(c, title, body, member_id, now))
    }

    /// Move an item to `status` (a card's next sync wins for card items).
    pub fn set_status(&self, id: &str, status: Status) -> Result<()> {
        self.update(id, "status", status.as_str())
    }

    /// Publish or hide an item explicitly.
    pub fn set_public(&self, id: &str, public: bool) -> Result<()> {
        self.update(id, "visibility", vis(public))
    }

    /// One item by id, private included.
    pub fn item(&self, id: &str) -> Result<Item> {
        let sql = format!("SELECT {COLS} FROM roadmap_items WHERE id = ?1");
        self.read(|c| {
            c.opt(&sql, params![id])?
                .ok_or_else(|| Error::NoItem(id.into()))
        })
    }

    fn update(&self, id: &str, col: &'static str, val: &str) -> Result<()> {
        let now = (self.clock)();
        let sql = format!("UPDATE roadmap_items SET {col} = ?2, updated_at = ?3 WHERE id = ?1");
        self.write(|c| match c.execute(&sql, params![id, val, now])? {
            0 => Err(Error::NoItem(id.into())),
            _ => Ok(()),
        })
    }
}
