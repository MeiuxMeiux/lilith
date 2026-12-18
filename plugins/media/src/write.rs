//! Writes after upload: metadata (rules checked, then the table re-checks) and uses
//! (which owner names which items, and whether it is published). Nothing is deleted.

use lilith_store::params;

use crate::{Error, Library, Meta, Result};

impl Library {
    /// Replace an item's metadata (rules checked first; the table re-checks).
    pub fn set_meta(&self, id: &str, meta: &Meta) -> Result<()> {
        meta.check()?;
        let now = (self.clock)();
        let n = self.db.write(|tx| {
            tx.execute(
                "UPDATE media_items SET alt = ?2, credit = ?3, licence = ?4, source_url = ?5, \
                 consent = ?6, has_person = ?7, focal_x = ?8, focal_y = ?9, updated_at = ?10 \
                 WHERE id = ?1 AND retired_at IS NULL",
                params![
                    id,
                    meta.alt,
                    meta.credit,
                    meta.licence,
                    meta.source_url,
                    meta.consent.as_str(),
                    meta.has_person,
                    meta.focal_x,
                    meta.focal_y,
                    now
                ],
            )
        })?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Record that `owner` (e.g. `content:page:<slug>`) uses exactly `ids` now, and
    /// whether it is published. Ids it no longer names drop to unpublished (kept, so
    /// history stays; nothing is deleted).
    pub fn set_uses(&self, owner: &str, ids: &[String], published: bool) -> Result<()> {
        let now = (self.clock)();
        self.db.write(|tx| {
            tx.execute(
                "UPDATE media_uses SET published = 0, updated_at = ?2 WHERE owner = ?1",
                params![owner, now],
            )?;
            for id in ids {
                tx.execute(
                    "INSERT INTO media_uses (item_id, owner, published, updated_at) \
                     SELECT id, ?2, ?3, ?4 FROM media_items WHERE id = ?1 \
                     ON CONFLICT (item_id, owner) DO UPDATE SET published = ?3, updated_at = ?4",
                    params![id, owner, published, now],
                )?;
            }
            Ok(())
        })?;
        Ok(())
    }
}
