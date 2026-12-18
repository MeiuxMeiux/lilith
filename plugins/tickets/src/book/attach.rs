//! Screenshots: count cap, magic-byte type (PNG/JPEG/WebP), 4 MB cap, 16 MP cap from
//! the header before any pixel buffer, one decode, then lilith-media ingest of that
//! image (re-encoded, so EXIF and GPS never survive). Quota and row share one write.

use lilith_media::{decode, prepare, sniff, Decoded, Kind, Limits};
use lilith_storage::ObjectStore;

use super::file::{over, shot_row};
use super::notes::attachments;
use super::{ticket, Book};
use crate::check::{ATTACH_MAX_BYTES, ATTACH_MAX_COUNT, SHOT_MAX_PIXELS};
use crate::row::Attachment;
use crate::{Error, Result};

/// The upload policy for ticket screenshots.
pub fn limits() -> Limits {
    Limits {
        max_bytes: ATTACH_MAX_BYTES,
        max_pixels: SHOT_MAX_PIXELS,
        ..Limits::default()
    }
}

/// Type by magic (GIF refused), pixel cap from the header, then the one full decode.
/// CPU-bound: async callers run it on `spawn_blocking` behind the decode gate.
pub fn decode_shot(bytes: &[u8]) -> Result<Decoded> {
    let lim = limits();
    if sniff(bytes, &lim)? == Kind::Gif {
        return Err(Error::BadType("image/gif"));
    }
    Ok(decode(bytes, &lim)?)
}

impl Book {
    /// Attach one screenshot. Refusals (4th file, wrong type, too big, bad image,
    /// over quota) happen before anything is stored. `limit` is the shared quota; what
    /// is used is read inside the write (SEC-T3), variants counted.
    pub fn attach<S: ObjectStore>(
        &self,
        objects: &S,
        id: &str,
        actor: &str,
        bytes: &[u8],
        limit: u64,
    ) -> Result<Attachment> {
        self.room(id)?;
        self.attach_decoded(objects, id, actor, &decode_shot(bytes)?, limit)
    }

    /// [`Book::attach`] for a shot already through [`decode_shot`] (decode once).
    pub fn attach_decoded<S: ObjectStore>(
        &self,
        objects: &S,
        id: &str,
        actor: &str,
        shot: &Decoded,
        limit: u64,
    ) -> Result<Attachment> {
        self.room(id)?;
        let p = prepare(shot)?;
        let now = (self.clock)();
        self.write(|c| {
            ticket(c, id)?;
            // Re-check inside the write: a racing upload cannot make a 4th row.
            if attachments(c, id)?.len() >= ATTACH_MAX_COUNT {
                return Err(Error::TooManyAttachments {
                    max: ATTACH_MAX_COUNT,
                });
            }
            over(c, p.need(), limit)?;
            shot_row(c, id, actor, &p.store(objects)?, now)
        })
    }
}

impl Book {
    /// `TooManyAttachments` when the ticket already holds the cap.
    fn room(&self, id: &str) -> Result<()> {
        if self.read(|c| Ok(attachments(c, id)?.len()))? >= ATTACH_MAX_COUNT {
            return Err(Error::TooManyAttachments {
                max: ATTACH_MAX_COUNT,
            });
        }
        Ok(())
    }
}
