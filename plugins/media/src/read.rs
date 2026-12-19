//! Reads: items, their variants, uses, and the one public lookup. A public byte is
//! served only for a live item that some published owner uses; objects are fetched by
//! the manifest key in `media_variants`, never by listing a bucket.

use lilith_storage::ObjectKey;
use lilith_store::{params, FromRow, Row};
use serde::Serialize;

use crate::{Consent, Error, Library, Meta, Result};

/// One item row (placeholder bytes left out).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub mime: String,
    pub bytes: i64,
    pub width: u32,
    pub height: u32,
    pub colour: String,
    pub meta: Meta,
    pub created_at: i64,
}

pub(crate) const COLS: &str =
    "id, kind, mime, bytes, width, height, colour, alt, credit, licence, \
    source_url, consent, has_person, focal_x, focal_y, created_at";

impl FromRow for Item {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let consent: String = r.get(11)?;
        Ok(Self {
            id: r.get(0)?,
            kind: r.get(1)?,
            mime: r.get(2)?,
            bytes: r.get(3)?,
            width: r.get(4)?,
            height: r.get(5)?,
            colour: r.get(6)?,
            meta: Meta {
                alt: r.get(7)?,
                credit: r.get(8)?,
                licence: r.get(9)?,
                source_url: r.get(10)?,
                // The CHECK constraint keeps consent in the set.
                consent: Consent::parse(&consent).unwrap_or(Consent::Ours),
                has_person: r.get(12)?,
                focal_x: r.get(13)?,
                focal_y: r.get(14)?,
            },
            created_at: r.get(15)?,
        })
    }
}

/// One stored variant of an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Variant {
    pub name: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub bytes: i64,
}

impl FromRow for Variant {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            name: r.get(0)?,
            mime: r.get(1)?,
            width: r.get(2)?,
            height: r.get(3)?,
            bytes: r.get(4)?,
        })
    }
}

/// The public path of one variant (the plugin mounts at `/p/media`).
pub fn src(id: &str, variant: &str) -> String {
    format!("/p/media/{id}/{variant}")
}

/// The item id named by an image block `src` (`/p/media/<id>/<variant>` or `media:<id>`).
pub fn id_of(src: &str) -> Option<&str> {
    let id = match src.strip_prefix("media:") {
        Some(id) => id,
        None => src.strip_prefix("/p/media/")?.split('/').next()?,
    };
    id.parse::<lilith_store::Ulid>().ok().map(|_| id)
}

impl Library {
    /// Live items, newest first.
    pub fn list(&self) -> Result<Vec<Item>> {
        let sql = format!(
            "SELECT {COLS} FROM media_items WHERE retired_at IS NULL ORDER BY created_at DESC, id DESC"
        );
        Ok(self.db.read(|c| c.all(&sql, []))?)
    }

    /// One live item.
    pub fn get(&self, id: &str) -> Result<Item> {
        let sql = format!("SELECT {COLS} FROM media_items WHERE id = ?1 AND retired_at IS NULL");
        self.db
            .read(|c| c.opt(&sql, params![id]))?
            .ok_or(Error::NotFound)
    }

    /// An item's variants, original first.
    pub fn variants(&self, id: &str) -> Result<Vec<Variant>> {
        let sql = "SELECT name, mime, width, height, bytes FROM media_variants \
                   WHERE item_id = ?1 ORDER BY name LIKE 'orig.%' DESC, width, name";
        Ok(self.db.read(|c| c.all(sql, params![id]))?)
    }

    /// Owners using an item, and whether each is published.
    pub fn uses(&self, id: &str) -> Result<Vec<(String, bool)>> {
        let sql = "SELECT owner, published FROM media_uses WHERE item_id = ?1 ORDER BY owner";
        Ok(self.db.read(|c| c.all(sql, params![id]))?)
    }

    /// `(mime, bytes)` of a public variant, or [`Error::NotFound`] when the item is
    /// unknown, retired, or used by no published owner. Blocking (object get).
    pub fn public(&self, id: &str, variant: &str) -> Result<(String, Vec<u8>)> {
        let sql = "SELECT v.mime, v.object_key FROM media_variants v \
                   JOIN media_items i ON i.id = v.item_id \
                   WHERE v.item_id = ?1 AND v.name = ?2 AND i.retired_at IS NULL \
                   AND EXISTS (SELECT 1 FROM media_uses u WHERE u.item_id = i.id AND u.published = 1)";
        let row: Option<(String, String)> = self.db.read(|c| c.opt(sql, params![id, variant]))?;
        let (mime, key) = row.ok_or(Error::NotFound)?;
        let bytes = self.objects.get(&ObjectKey::parse(&key)?)?;
        Ok((mime, bytes))
    }
}
