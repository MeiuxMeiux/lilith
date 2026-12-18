//! `Index`: the `storage_objects` table behind typed calls. Reads never touch a bucket.

use std::collections::BTreeMap;
use std::path::Path;

use lilith_store::{params, Store};

use super::{check_bucket, schema, Entry, Manifest, ManifestError, Result};
use crate::{sha256_hex, ObjectKey, ObjectStore};

/// One object as the database records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRecord {
    pub bucket: String,
    pub key: ObjectKey,
    pub class: String,
    pub sha256: String,
    pub size: u64,
}

impl ObjectRecord {
    /// Describe `bytes` stored at `key` in `bucket`.
    pub fn of(bucket: &str, class: &str, key: ObjectKey, bytes: &[u8]) -> Self {
        Self {
            bucket: bucket.to_owned(),
            key,
            class: class.to_owned(),
            sha256: sha256_hex(bytes),
            size: bytes.len() as u64,
        }
    }
}

/// The object table plus each bucket's public base URL.
#[derive(Debug)]
pub struct Index {
    pub(super) store: Store,
    bases: BTreeMap<String, String>,
}

impl Index {
    /// Install the storage migrations on the database file at `db`, then open it.
    pub fn open(db: &Path) -> Result<Self> {
        schema::install(db)?;
        Ok(Self {
            store: Store::open(db)?,
            bases: BTreeMap::new(),
        })
    }

    /// Set the public base URL that keys in `bucket` resolve under.
    pub fn with_base(mut self, bucket: &str, base_url: &str) -> Result<Self> {
        check_bucket(bucket)?;
        let base = base_url.trim_end_matches('/').to_owned();
        self.bases.insert(bucket.to_owned(), base);
        Ok(self)
    }

    /// Record (or update) an object; `true` when the row changed, so the bucket's
    /// manifest is stale and the caller should tell its [`super::Debouncer`].
    pub fn record(&self, rec: &ObjectRecord, now_ms: i64) -> Result<bool> {
        check_bucket(&rec.bucket)?;
        if rec.class.is_empty() || rec.class.contains(['\t', '\n']) {
            return Err(ManifestError::BadRecord("bad class".into()));
        }
        let size = i64::try_from(rec.size).map_err(|_| ManifestError::BadRecord("size".into()))?;
        let n = self.store.write(|c| {
            c.execute(
                "INSERT INTO storage_objects (bucket, key, class, sha256, size, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (bucket, key) DO UPDATE
                 SET class = excluded.class, sha256 = excluded.sha256, size = excluded.size
                 WHERE class IS NOT excluded.class OR sha256 IS NOT excluded.sha256
                    OR size IS NOT excluded.size",
                params![
                    rec.bucket,
                    rec.key.as_str(),
                    rec.class,
                    rec.sha256,
                    size,
                    now_ms
                ],
            )
        })?;
        Ok(n > 0)
    }

    /// Public URL for `key` in `bucket`, from the database alone (no bucket call);
    /// `None` when the object is not recorded.
    pub fn resolve(&self, bucket: &str, key: &str) -> Result<Option<String>> {
        let base = self
            .bases
            .get(bucket)
            .ok_or_else(|| ManifestError::UnknownBucket(bucket.to_owned()))?;
        let hit: Option<(String,)> = self.store.read(|c| {
            c.opt(
                "SELECT key FROM storage_objects WHERE bucket = ?1 AND key = ?2",
                params![bucket, key],
            )
        })?;
        Ok(hit.map(|(k,)| format!("{base}/{k}")))
    }

    /// The bucket's manifest, built from the database.
    pub fn manifest(&self, bucket: &str) -> Result<Manifest> {
        check_bucket(bucket)?;
        let rows: Vec<(String, String, String, i64)> = self.store.read(|c| {
            c.all(
                "SELECT key, class, sha256, size FROM storage_objects
                 WHERE bucket = ?1 ORDER BY key",
                params![bucket],
            )
        })?;
        let entries = rows
            .into_iter()
            .map(|(key, class, sha256, size)| {
                Ok(Entry {
                    key: ObjectKey::parse(&key)?,
                    class,
                    sha256,
                    size: u64::try_from(size).unwrap_or(0),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Manifest {
            bucket: bucket.to_owned(),
            entries,
        })
    }

    /// Write the bucket's manifest object: exactly one put.
    pub fn write_manifest(&self, bucket: &str, objects: &dyn ObjectStore) -> Result<()> {
        let m = self.manifest(bucket)?;
        objects.put(&Manifest::object_key(bucket)?, &m.encode())?;
        Ok(())
    }
}
