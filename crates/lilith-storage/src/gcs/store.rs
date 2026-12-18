//! Async object calls and the blocking [`ObjectStore`] impl, delegated to the S3
//! engine with credential errors re-worded for GCS.

use super::{errors::reword, GcsStore};
use crate::r2::PutOptions;
use crate::{ObjectKey, ObjectMeta, ObjectStore, OpCounts, PutOutcome, Result, SigningKey};

impl GcsStore {
    /// PUT one object (XML multipart at or above the bucket threshold).
    pub async fn put_object(&self, key: &ObjectKey, bytes: &[u8], o: &PutOptions) -> Result<()> {
        self.engine.put_object(key, bytes, o).await.map_err(reword)
    }

    /// GET the whole object (capped by the read capability's byte limit).
    pub async fn get_object(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.engine.get_object(key).await.map_err(reword)
    }

    /// HEAD: size, or `None` when absent.
    pub async fn head_object(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.engine.head_object(key).await.map_err(reword)
    }

    /// DELETE one key (head first decides the return value).
    pub async fn delete_object(&self, key: &ObjectKey) -> Result<bool> {
        self.engine.delete_object(key).await.map_err(reword)
    }

    /// Abort an XML multipart upload (frees its parts).
    pub async fn abort_multipart(&self, key: &ObjectKey, upload_id: &str) -> Result<()> {
        self.engine
            .abort_multipart(key, upload_id)
            .await
            .map_err(reword)
    }

    /// SigV4 query-signed GET valid `ttl_secs` (1..=604800) from `now_unix`; local.
    pub fn presign_get(&self, key: &ObjectKey, now_unix: u64, ttl_secs: u64) -> Result<String> {
        self.engine
            .presign_get(key, now_unix, ttl_secs)
            .map_err(reword)
    }
}

impl ObjectStore for GcsStore {
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome> {
        self.engine.put(key, bytes).map_err(reword)
    }
    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.engine.get(key).map_err(reword)
    }
    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.engine.head(key).map_err(reword)
    }
    fn delete(&self, key: &ObjectKey) -> Result<bool> {
        self.engine.delete(key).map_err(reword)
    }
    /// SigV4 presigned GET; `_signing_key` is unused (the per-day key comes from the
    /// bucket's vault-held HMAC secret).
    fn sign_url(&self, key: &ObjectKey, now: u64, ttl: u64, k: &SigningKey) -> Result<String> {
        self.engine.sign_url(key, now, ttl, k).map_err(reword)
    }
    fn ops(&self) -> OpCounts {
        self.engine.ops()
    }
}
