//! Prepare, then store (SEC-T3): [`prepare`] does every encode in memory (original +
//! width variants, colour, placeholder) and knows the full charge before anything is
//! written; [`Prepared::store`] puts the objects. A caller can check its quota for a
//! whole upload (several images) inside its own write transaction, between the two.

use crate::encode::{out_kind, resize, variant_kind};
use crate::ingest::{Ingested, Stored, MEDIA_CLASS};
use crate::{dominant_hex, encode, placeholder, plan_widths, Decoded, Kind, Result};
use lilith_storage::ObjectStore;

/// One encoded object waiting to be stored.
#[derive(Debug, Clone)]
struct Blob {
    width: u32,
    height: u32,
    kind: Kind,
    data: Vec<u8>,
}

/// An image fully encoded in memory; nothing stored yet.
#[derive(Debug, Clone)]
pub struct Prepared {
    source: Kind,
    blobs: Vec<Blob>,
    colour: String,
    placeholder: Vec<u8>,
}

/// Encode `d` (re-encoded original first, then its width variants).
pub fn prepare(d: &Decoded) -> Result<Prepared> {
    let ok = out_kind(d.kind);
    let (w0, h0) = (d.image.width(), d.image.height());
    let data = encode(&d.image, ok)?;
    let mut blobs = vec![Blob {
        width: w0,
        height: h0,
        kind: ok,
        data,
    }];
    let vk = variant_kind(&d.image, d.kind);
    for w in plan_widths(w0) {
        let v = resize(&d.image, w);
        let data = encode(&v, vk)?;
        blobs.push(Blob {
            width: v.width(),
            height: v.height(),
            kind: vk,
            data,
        });
    }
    Ok(Prepared {
        source: d.kind,
        blobs,
        colour: dominant_hex(&d.image),
        placeholder: placeholder(&d.image)?,
    })
}

impl Prepared {
    /// Bytes this image charges once stored: original + every variant.
    pub fn need(&self) -> u64 {
        self.blobs.iter().map(|b| b.data.len() as u64).sum()
    }

    /// Put every object (content-addressed, so a retry is idempotent).
    pub fn store<S: ObjectStore>(&self, store: &S) -> Result<Ingested> {
        let mut stored = Vec::with_capacity(self.blobs.len());
        for b in &self.blobs {
            let (key, _) = store.put_content(MEDIA_CLASS, &b.data)?;
            stored.push(Stored {
                key,
                mime: b.kind.mime(),
                width: b.width,
                height: b.height,
                bytes: b.data.len() as u64,
            });
        }
        let original = stored.remove(0);
        Ok(Ingested {
            source: self.source,
            mime: original.mime,
            original,
            variants: stored,
            colour: self.colour.clone(),
            placeholder: self.placeholder.clone(),
            charged: self.need(),
        })
    }
}
