//! Retire and restore: retiring sets `retired_at` (the item leaves the library, the
//! picker and the public route); restoring clears it, so the item comes back unchanged.
//! Rows and objects are never deleted. An item some published owner uses is refused
//! ([`Error::InUse`] names the owners), checked in the same transaction as the write.

use lilith_store::params;

use crate::read::COLS;
use crate::{Error, Item, Library, Result};

const PUBLISHED_USERS: &str =
    "SELECT owner FROM media_uses WHERE item_id = ?1 AND published = 1 ORDER BY owner";

impl Library {
    /// Retire a live item no published owner uses.
    pub fn retire(&self, id: &str) -> Result<()> {
        let now = (self.clock)();
        self.db.write(|tx| {
            let users: Vec<(String,)> = tx.all(PUBLISHED_USERS, params![id])?;
            if !users.is_empty() {
                return Ok(Err(Error::InUse(users.into_iter().map(|u| u.0).collect())));
            }
            let n = tx.execute(
                "UPDATE media_items SET retired_at = ?2, updated_at = ?2 \
                 WHERE id = ?1 AND retired_at IS NULL",
                params![id, now],
            )?;
            Ok(if n == 0 { Err(Error::NotFound) } else { Ok(()) })
        })?
    }

    /// Bring a retired item back as it was.
    pub fn restore(&self, id: &str) -> Result<()> {
        let now = (self.clock)();
        let n = self.db.write(|tx| {
            tx.execute(
                "UPDATE media_items SET retired_at = NULL, updated_at = ?2 \
                 WHERE id = ?1 AND retired_at IS NOT NULL",
                params![id, now],
            )
        })?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Retired items, most recently retired first.
    pub fn retired(&self) -> Result<Vec<Item>> {
        let sql = format!(
            "SELECT {COLS} FROM media_items WHERE retired_at IS NOT NULL \
             ORDER BY retired_at DESC, id DESC"
        );
        Ok(self.db.read(|c| c.all(&sql, []))?)
    }
}
