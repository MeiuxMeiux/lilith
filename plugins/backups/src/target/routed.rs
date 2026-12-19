//! [`Routed`]: the object store runs and drills use. A put goes to the current target
//! and records (key -> target) first; get/head/delete/sign read that record, so an object
//! is always read back from where it was written. No record = the bucket (runs from
//! before HEARTH-08).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_storage::{LocalStore, ObjectKey, ObjectMeta, ObjectStore, OpCounts, PutOutcome};
use lilith_storage::{Result, SigningKey, StorageError};
use lilith_store::{params, Store};

use super::{current, Target};

type Objects = Arc<dyn ObjectStore + Send + Sync>;

/// The bucket plus any folder targets, routed per object.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds store handles
pub struct Routed {
    store: Store,
    bucket: Objects,
}

fn fail(e: impl std::fmt::Display) -> StorageError {
    StorageError::Transport(format!("backups target: {e}"))
}

fn now_ms() -> i64 {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    i64::try_from(ms).unwrap_or(i64::MAX)
}

impl Routed {
    /// `store` holds the backups tables (v5 applied); `bucket` is the default target.
    pub fn new(store: Store, bucket: Objects) -> Self {
        Self { store, bucket }
    }

    fn open(&self, t: &Target) -> Result<Objects> {
        match t {
            Target::Bucket => Ok(self.bucket.clone()),
            Target::Folder(p) => Ok(Arc::new(LocalStore::new(p)?)),
        }
    }

    /// Where `key` was written (`None`: never recorded).
    fn recorded(&self, key: &ObjectKey) -> Result<Option<Target>> {
        let row: Option<(String, String)> = self
            .store
            .read(|c| {
                c.opt(
                    "SELECT kind, path FROM backups_object_targets WHERE object_key = ?1",
                    params![key.as_str()],
                )
            })
            .map_err(fail)?;
        Ok(row.map(|(k, p)| Target::from_row(&k, &p)))
    }

    fn of(&self, key: &ObjectKey) -> Result<Objects> {
        self.open(&self.recorded(key)?.unwrap_or(Target::Bucket))
    }
}

impl ObjectStore for Routed {
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome> {
        let t = match self.recorded(key)? {
            Some(t) => t,
            None => {
                let t = current(&self.store).map_err(fail)?;
                let objects = self.open(&t)?; // an unusable folder fails before the record
                self.store
                    .write(|c| {
                        c.execute(
                            "INSERT INTO backups_object_targets (object_key, at, kind, path)
                             VALUES (?1, ?2, ?3, ?4)",
                            params![key.as_str(), now_ms(), t.kind(), t.path()],
                        )
                    })
                    .map_err(fail)?;
                return objects.put(key, bytes);
            }
        };
        self.open(&t)?.put(key, bytes)
    }
    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.of(key)?.get(key)
    }
    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.of(key)?.head(key)
    }
    fn delete(&self, key: &ObjectKey) -> Result<bool> {
        self.of(key)?.delete(key)
    }
    fn sign_url(&self, key: &ObjectKey, now: u64, ttl: u64, sk: &SigningKey) -> Result<String> {
        self.of(key)?.sign_url(key, now, ttl, sk)
    }
    fn ops(&self) -> OpCounts {
        self.bucket.ops()
    }
}
