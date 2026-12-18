//! Reading a profile file takes two logged steps: [`Household::open_file`] logs the open
//! and mints a 60 s keyed link; [`Household::read_file`] checks the link and logs the read.

use lilith_storage::ObjectKey;
use lilith_store::params;

use crate::access::{put, Kind};
use crate::code::ct_eq;
use crate::model::{Error, Result};
use crate::timeline::Subject;
use crate::Household;

/// How long an opened file link stays good (ms).
pub const LINK_TTL: i64 = 60_000;

/// The content type for stored bytes (sniffed again on read).
pub fn mime(b: &[u8]) -> &'static str {
    match b {
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        _ if b.starts_with(b"%PDF-") => "application/pdf",
        _ => "image/webp",
    }
}

impl Household {
    fn sig(&self, fid: &str, exp: i64) -> Result<String> {
        let m = self
            .sealer
            .mac("household-file-open", format!("{fid}\0{exp}").as_bytes());
        let m = m.map_err(Error::Seal)?;
        Ok(m.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Upload a file to a profile (staff `actor`).
    /// Log the open and mint a short-lived link query `(exp, sig)` for file `fid`.
    pub fn open_file(&self, actor: &str, s: &Subject, fid: &str) -> Result<(i64, String, i64)> {
        let now = self.now();
        self.db.write(|c| {
            let live = c.opt::<(i64,)>(
                "SELECT 1 FROM household_files WHERE id = ?1 AND subject_kind = ?2 AND subject = ?3 \
                 AND purged_at IS NULL",
                params![fid, s.word(), s.id],
            )?;
            if live.is_none() {
                return Ok(Err(Error::Unknown));
            }
            put(c, now, actor, &s.id, "file.open", Kind::View, fid)?;
            Ok(Ok(()))
        })??;
        let exp = now + LINK_TTL;
        Ok((exp, self.sig(fid, exp)?, now))
    }

    /// Bytes for a link minted by [`Household::open_file`]; every read is logged.
    pub fn read_file(&self, actor: &str, fid: &str, exp: i64, sig: &str) -> Result<Vec<u8>> {
        let now = self.now();
        if exp < now
            || exp > now + LINK_TTL
            || !ct_eq(self.sig(fid, exp)?.as_bytes(), sig.as_bytes())
        {
            return Err(Error::Unknown);
        }
        let key = self.db.write(|c| {
            let row = c.opt::<(String, String)>(
                "SELECT subject, object_key FROM household_files WHERE id = ?1 \
                 AND purged_at IS NULL AND object_key IS NOT NULL",
                [fid],
            )?;
            let Some((subject, key)) = row else {
                return Ok(Err(Error::Unknown));
            };
            put(c, now, actor, &subject, "file.read", Kind::View, fid)?;
            Ok(Ok(key))
        })??;
        let key = ObjectKey::parse(&key).map_err(|e| Error::Objects(e.to_string()))?;
        self.objects
            .get(&key)
            .map_err(|e| Error::Objects(e.to_string()))
    }
}
