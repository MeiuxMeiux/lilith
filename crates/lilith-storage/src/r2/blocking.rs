//! Presigned GET (local, no request) and the blocking [`ObjectStore`] impl.

use super::{sigv4, PutOptions, R2Store};
use crate::{ObjectKey, ObjectMeta, ObjectStore, Op, OpCounts, PutOutcome};
use crate::{Result, SigningKey, StorageError};

impl R2Store {
    /// Presigned GET valid `ttl_secs` (1..=604800) from `now_unix`; local, no request.
    pub fn presign_get(&self, key: &ObjectKey, now_unix: u64, ttl_secs: u64) -> Result<String> {
        if ttl_secs == 0 || ttl_secs > 604_800 {
            return Err(StorageError::BadConfig(
                "presign ttl must be 1..=604800 seconds",
            ));
        }
        self.ops.record(Op::Sign);
        let amz = sigv4::amz_date(now_unix);
        let scope = sigv4::scope(&amz[..8], &self.cfg.region, "s3");
        let akid = self.creds.access_key_id();
        let q: Vec<(String, String)> = [
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_string()),
            ("X-Amz-Credential", format!("{akid}/{scope}")),
            ("X-Amz-Date", amz.clone()),
            ("X-Amz-Expires", ttl_secs.to_string()),
            ("X-Amz-SignedHeaders", "host".to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let path = format!(
            "/{}/{}",
            self.cfg.bucket,
            sigv4::uri_encode(key.as_str(), true)
        );
        let host = [("host".to_string(), self.cfg.host.clone())];
        let c = sigv4::Canonical {
            method: "GET",
            path: &path,
            query: &q,
            headers: &host,
            payload_sha256: "UNSIGNED-PAYLOAD",
        };
        let sk = self.creds.signing_key(&amz[..8], &self.cfg.region, "s3")?;
        let (_, sig) = sigv4::signature(&c, &amz, &scope, sk.bytes());
        let query = sigv4::canonical_query(&q);
        Ok(format!(
            "https://{}{path}?{query}&X-Amz-Signature={sig}",
            self.cfg.host
        ))
    }
}

impl ObjectStore for R2Store {
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome> {
        self.block(self.put_object(key, bytes, &PutOptions::default()))?;
        Ok(PutOutcome::Written)
    }
    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.block(self.get_object(key))
    }
    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.block(self.head_object(key))
    }
    fn delete(&self, key: &ObjectKey) -> Result<bool> {
        self.block(self.delete_object(key))
    }
    /// SigV4 presigned GET. `_signing_key` is unused: the per-day key comes from the
    /// bucket's vault credentials.
    fn sign_url(
        &self,
        key: &ObjectKey,
        now: u64,
        ttl: u64,
        _signing_key: &SigningKey,
    ) -> Result<String> {
        self.presign_get(key, now, ttl)
    }
    fn ops(&self) -> OpCounts {
        self.ops.snapshot()
    }
}
