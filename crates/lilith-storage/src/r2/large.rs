//! Chunked upload over the multipart primitives; any failure aborts the upload so
//! no orphaned parts keep billing.

use super::{PutOptions, R2Store};
use crate::{ObjectKey, Result, StorageError};

impl R2Store {
    /// Upload `bytes` in `part_size` chunks; aborts on any failure and returns that error.
    pub async fn put_large(&self, key: &ObjectKey, bytes: &[u8], o: &PutOptions) -> Result<()> {
        let id = self.create_multipart(key, o).await?;
        match self.parts_then_complete(key, &id, bytes).await {
            Ok(()) => Ok(()),
            Err(e) => {
                // Best effort: the original error is what the caller needs to see.
                let _ = self.abort_multipart(key, &id).await;
                Err(e)
            }
        }
    }

    async fn parts_then_complete(&self, key: &ObjectKey, id: &str, bytes: &[u8]) -> Result<()> {
        let mut parts = Vec::new();
        for (i, chunk) in bytes.chunks(self.cfg.part_size).enumerate() {
            let n = u32::try_from(i + 1).map_err(|_| StorageError::BadConfig("too many parts"))?;
            if n > 10_000 {
                return Err(StorageError::BadConfig(
                    "more than 10000 parts; raise part_size",
                ));
            }
            parts.push((n, self.upload_part(key, id, n, chunk).await?));
        }
        self.complete_multipart(key, id, &parts).await
    }
}
