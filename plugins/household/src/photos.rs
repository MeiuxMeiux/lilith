//! Private photos: a kid photo only with the guardian's consent (recorded on the row),
//! an optional pickup-person photo. JPEG/PNG/WebP by magic bytes, at most 8 MB, stored
//! content-addressed in the host's private object store; an object no row uses any more
//! is deleted.

use lilith_storage::ObjectKey;
use lilith_store::{params, Conn};

use crate::access::{put, Kind};
use crate::kids::owned;
use crate::model::{Error, Result, MAX_PHOTO};
use crate::Household;

const CLASS: &str = "household-photo";

/// JPEG, PNG or WebP by their first bytes.
pub fn is_photo(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF])
        || b.starts_with(b"\x89PNG\r\n\x1a\n")
        || (b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP")
}

/// How many rows still point at `key`.
pub(crate) fn uses(c: &Conn<'_>, key: &str) -> lilith_store::Result<i64> {
    let (n,) = c.one::<(i64,)>(
        "SELECT (SELECT COUNT(*) FROM household_dependents WHERE photo_key = ?1) + \
                (SELECT COUNT(*) FROM household_pickups WHERE photo_key = ?1) + \
                (SELECT COUNT(*) FROM household_files WHERE object_key = ?1)",
        [key],
    )?;
    Ok(n)
}

impl Household {
    /// Delete objects in `keys` that no row uses any more.
    pub(crate) fn drop_unused(&self, keys: Vec<String>) -> Result<()> {
        for k in keys {
            if self.db.read(|c| uses(c, &k))? == 0 {
                let key = ObjectKey::parse(&k).map_err(|e| Error::Objects(e.to_string()))?;
                self.objects
                    .delete(&key)
                    .map_err(|e| Error::Objects(e.to_string()))?;
            }
        }
        Ok(())
    }

    fn store_photo(&self, bytes: &[u8]) -> Result<String> {
        if bytes.len() > MAX_PHOTO {
            return Err(Error::TooLarge);
        }
        if !is_photo(bytes) {
            return Err(Error::BadType);
        }
        let (key, _) = self
            .objects
            .put_content(CLASS, bytes)
            .map_err(|e| Error::Objects(e.to_string()))?;
        Ok(key.as_str().to_string())
    }

    /// Set a kid's photo; refused without `consent` (the guardian's switch).
    pub fn kid_photo(&self, guardian: &str, id: &str, consent: bool, bytes: &[u8]) -> Result<()> {
        if !consent {
            return Err(Error::ConsentRequired);
        }
        self.db
            .read(|c| Ok(owned(c, "household_dependents", id, guardian)))??;
        let key = self.store_photo(bytes)?;
        let now = self.now();
        let old = self.db.write(|c| {
            let old = c.opt::<(Option<String>,)>(
                "SELECT photo_key FROM household_dependents WHERE id = ?1",
                [id],
            )?;
            c.execute(
                "UPDATE household_dependents SET photo_key = ?1, photo_consent_by = ?2, \
                 photo_consent_at = ?3, updated = ?3 WHERE id = ?4",
                params![key, guardian, now, id],
            )?;
            put(c, now, guardian, id, "photo.set", Kind::Change, "consent")?;
            Ok(old.and_then(|o| o.0))
        })?;
        self.drop_unused(old.into_iter().filter(|o| *o != key).collect())
    }

    /// Set a pickup person's photo.
    pub fn pickup_photo(&self, guardian: &str, id: &str, bytes: &[u8]) -> Result<()> {
        self.db
            .read(|c| Ok(owned(c, "household_pickups", id, guardian)))??;
        let key = self.store_photo(bytes)?;
        let now = self.now();
        let old = self.db.write(|c| {
            let old = c.opt::<(Option<String>,)>(
                "SELECT photo_key FROM household_pickups WHERE id = ?1",
                [id],
            )?;
            c.execute(
                "UPDATE household_pickups SET photo_key = ?1, updated = ?2 WHERE id = ?3",
                params![key, now, id],
            )?;
            put(c, now, guardian, id, "pickup.photo.set", Kind::Change, "")?;
            Ok(old.and_then(|o| o.0))
        })?;
        self.drop_unused(old.into_iter().filter(|o| *o != key).collect())
    }
}
