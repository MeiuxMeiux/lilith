//! The staff medical read: a typed reason, logged per read (access log + host audit) in
//! the same transaction that fetches the sealed blob.

use lilith_store::AuditEvent;

use crate::access::{put, Kind};
use crate::kids::bound;
use crate::model::{Error, Result, MAX_REASON, REASON_MIN};
use crate::Household;

/// Overwrite a plaintext buffer before it is dropped (black_box keeps the stores).
pub(crate) fn wipe(b: &mut [u8]) {
    for x in b.iter_mut() {
        *x = std::hint::black_box(0);
    }
}

impl Household {
    /// Staff: open one dependent's sealed notes with a typed reason; the read is logged
    /// (access log + host audit) in the same transaction. Returns (notes, read at ms).
    pub fn medical(&self, actor: &str, id: &str, reason: &str) -> Result<(String, i64)> {
        let reason = reason.trim();
        let n = reason.chars().count();
        if !(REASON_MIN..=MAX_REASON).contains(&n) || reason.chars().any(char::is_control) {
            return Err(Error::Reason);
        }
        let now = self.now();
        let blob = self.db.write_audited(|c| {
            let row = c.opt::<(Option<Vec<u8>>,)>(
                "SELECT notes_sealed FROM household_dependents WHERE id = ?1",
                [id],
            )?;
            let Some((blob,)) = row else {
                return Ok((None, None));
            };
            put(c, now, actor, id, "medical.read", Kind::View, reason)?;
            let ev = AuditEvent {
                actor: actor.into(),
                action: "household.medical.read".into(),
                target: id.into(),
                data: serde_json::json!({ "reason": reason }).to_string(),
            };
            Ok((Some(blob), Some(ev)))
        })?;
        let Some(blob) = blob else {
            return Err(Error::Unknown);
        };
        let Some(blob) = blob else {
            return Ok((String::new(), now));
        };
        let mut plain = self.sealer.open(&blob).map_err(Error::Seal)?;
        let prefix = bound(id, "");
        let out = match plain.strip_prefix(prefix.as_slice()) {
            Some(rest) => String::from_utf8_lossy(rest).into_owned(),
            None => String::new(),
        };
        let ok = plain.starts_with(&prefix);
        wipe(&mut plain);
        if !ok {
            return Err(Error::Seal("bound id mismatch".into()));
        }
        Ok((out, now))
    }
}
