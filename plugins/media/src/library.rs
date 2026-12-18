//! The library: uploads in, rows in `media_items` / `media_variants`, objects through
//! lilith-storage (local or bucket; content-addressed; never listed). Every encode and
//! refusal happens before the first object is put; rows are written in one transaction.

use std::sync::Arc;

use lilith_media::MEDIA_CLASS;
use lilith_storage::{sha256_hex, ObjectStore};
use lilith_store::{params, PluginStore, Ulid};

use crate::variants::{cut, Blob};
use crate::{sniff, Caps, Meta, Result};

/// Object store handle (local dir or bucket).
pub type Objects = Arc<dyn ObjectStore + Send + Sync>;
/// Milliseconds since the Unix epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The media library over a store walled to `media_`.
#[derive(Clone)]
pub struct Library {
    pub(crate) db: PluginStore,
    pub(crate) objects: Objects,
    pub(crate) clock: Clock,
    pub(crate) caps: Caps,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("caps", &self.caps)
            .finish_non_exhaustive()
    }
}

const INSERT_ITEM: &str = "INSERT INTO media_items (id, kind, mime, sha256, bytes, width, \
    height, alt, credit, licence, source_url, consent, has_person, focal_x, focal_y, colour, \
    placeholder, created_by, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, \
    ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?19)";
const INSERT_VARIANT: &str = "INSERT INTO media_variants (item_id, name, mime, width, height, \
    bytes, object_key) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";

impl Library {
    /// A library over `db` (walled to `media_`) and `objects`, with the default caps.
    pub fn new(db: PluginStore, objects: Objects, clock: Clock) -> Self {
        Self {
            db,
            objects,
            clock,
            caps: Caps::default(),
        }
    }

    /// The same library with other caps.
    pub fn with_caps(mut self, caps: Caps) -> Self {
        self.caps = caps;
        self
    }

    /// Type, check, re-encode and store one upload by `actor`; returns the item id.
    /// Blocking (decode + object puts): call from `spawn_blocking` in async code.
    pub fn upload(&self, bytes: &[u8], meta: &Meta, actor: &str) -> Result<String> {
        meta.check()?;
        let s = sniff::sniff(bytes, &self.caps)?;
        let c = cut(bytes, s, &self.caps)?;
        let mut keys = Vec::with_capacity(c.blobs.len());
        for b in &c.blobs {
            keys.push(self.objects.put_content(MEDIA_CLASS, &b.data)?.0);
        }
        let orig: &Blob = &c.blobs[0];
        let id = Ulid::new().to_string();
        let now = (self.clock)();
        self.db.write(|tx| {
            tx.execute(
                INSERT_ITEM,
                params![
                    id,
                    c.kind,
                    orig.mime,
                    sha256_hex(&orig.data),
                    orig.data.len() as i64,
                    orig.width,
                    orig.height,
                    meta.alt,
                    meta.credit,
                    meta.licence,
                    meta.source_url,
                    meta.consent.as_str(),
                    meta.has_person,
                    meta.focal_x,
                    meta.focal_y,
                    c.colour,
                    c.placeholder,
                    actor,
                    now
                ],
            )?;
            for (b, k) in c.blobs.iter().zip(&keys) {
                tx.execute(
                    INSERT_VARIANT,
                    params![
                        id,
                        b.name,
                        b.mime,
                        b.width,
                        b.height,
                        b.data.len() as i64,
                        k.as_str()
                    ],
                )?;
            }
            Ok(())
        })?;
        Ok(id)
    }
}
