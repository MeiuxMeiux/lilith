//! Screenshot plumbing for the routes: the shared media object store (behind `dyn`),
//! and [`file`]: every shot decoded and encoded once (and refused) before the ticket
//! row exists; the product-wide quota is checked in the same write as the rows.

use std::sync::Arc;

use axum::body::Bytes;
use lilith_media::prepare;
use lilith_storage::SigningKey;
use lilith_storage::{ObjectKey, ObjectMeta, ObjectStore, OpCounts, PutOutcome, Result};

use crate::book::decode_shot;
use crate::row::Ticket;
use crate::NewTicket;

/// The media object store the host hands in (the database manifest is the truth;
/// nothing here lists it).
pub type Objects = Arc<dyn ObjectStore + Send + Sync>;

/// `ObjectStore` over a `dyn` handle, for the generic book and media calls.
#[allow(missing_debug_implementations)] // a borrowed service handle, never printed
pub struct Dyn<'a>(pub &'a (dyn ObjectStore + Send + Sync));

impl ObjectStore for Dyn<'_> {
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome> {
        self.0.put(key, bytes)
    }
    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.0.get(key)
    }
    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.0.head(key)
    }
    fn delete(&self, key: &ObjectKey) -> Result<bool> {
        self.0.delete(key)
    }
    fn sign_url(&self, key: &ObjectKey, now: u64, ttl: u64, sk: &SigningKey) -> Result<String> {
        self.0.sign_url(key, now, ttl, sk)
    }
    fn ops(&self) -> OpCounts {
        self.0.ops()
    }
}

/// Decode every shot (type by magic, GIF refused, 16 MP header cap, one full decode)
/// and encode it with its variants in memory, then file the ticket and its shots in
/// one write with the quota checked first ([`crate::Book::file_with`]), its audit
/// event appended by the store handle's host sink in that write. A refusal stores and audits nothing. Blocking: the route runs it on `spawn_blocking` holding a gate permit.
pub(super) fn file(
    w: &super::TicketsWeb,
    new: &NewTicket,
    shots: &[Bytes],
) -> crate::Result<Ticket> {
    let mut ready = Vec::with_capacity(shots.len());
    for s in shots {
        ready.push(prepare(&decode_shot(s)?)?);
    }
    w.book
        .file_with(&Dyn(&*w.objects), new, &ready, w.quota, |t, rows| {
            Some(super::audit::filing(t, rows))
        })
}
