//! [`Bucket`]: a granted bucket handed out by [`Ctx::bucket`].

use crate::caps::{CapError, Ctx, Intent};

impl<H> std::fmt::Debug for Bucket<'_, '_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bucket")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// A granted bucket. Keys are relative to it; there is no list.
pub struct Bucket<'c, 'a, H> {
    pub(super) ctx: &'c Ctx<'a, H>,
    pub(super) name: String,
}

impl<H> Bucket<'_, '_, H> {
    pub fn put(&self, key: &str, bytes: &[u8]) -> Result<(), CapError> {
        let (bucket, key2) = (self.name.clone(), key.to_string());
        self.ctx.dry_gate(|| Intent::Put {
            bucket,
            key: key2,
            bytes: bytes.len(),
        })?;
        let b = self.ctx.ports.buckets;
        b.put(&self.name, key, bytes).map_err(CapError::Backend)
    }
    pub fn get(&self, key: &str) -> Result<Vec<u8>, CapError> {
        let (bucket, key2) = (self.name.clone(), key.to_string());
        self.ctx.dry_gate(|| Intent::Get { bucket, key: key2 })?;
        let b = self.ctx.ports.buckets;
        b.get(&self.name, key).map_err(CapError::Backend)
    }
    pub fn head(&self, key: &str) -> Result<Option<u64>, CapError> {
        let (bucket, key2) = (self.name.clone(), key.to_string());
        self.ctx.dry_gate(|| Intent::Head { bucket, key: key2 })?;
        let b = self.ctx.ports.buckets;
        b.head(&self.name, key).map_err(CapError::Backend)
    }
}
