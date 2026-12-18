//! All-or-nothing writes: a typed refusal anywhere in the closure rolls the whole
//! `BEGIN IMMEDIATE` transaction back (PluginStore::write commits on Ok), then is returned.
//! Used where writes interleave with checks (checkout, fulfilment).

use lilith_store::{AuditEvent, Conn, PluginStore};

use crate::error::{Result, Tx};

pub(crate) fn atomic<T>(store: &PluginStore, f: impl FnOnce(&Conn<'_>) -> Tx<T>) -> Result<T> {
    let mut why = None;
    let out = store.write(|t| match f(t)? {
        Ok(v) => Ok(v),
        Err(e) => {
            why = Some(e);
            Err(lilith_store::Error::Refused(
                "commerce refusal: rolled back".into(),
            ))
        }
    });
    match (out, why) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// [`atomic`] whose `Ok` also appends `ev` through the host's audit sink, in the same
/// transaction (after the walled closure): change and audit row commit together.
pub(crate) fn atomic_audited<T>(
    store: &PluginStore,
    ev: AuditEvent,
    f: impl FnOnce(&Conn<'_>) -> Tx<T>,
) -> Result<T> {
    let mut why = None;
    let out = store.write_audited(|t| match f(t)? {
        Ok(v) => Ok((v, Some(ev))),
        Err(e) => {
            why = Some(e);
            Err(lilith_store::Error::Refused(
                "commerce refusal: rolled back".into(),
            ))
        }
    });
    match (out, why) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// SHA-256 hex of a secret (guest token, coupon code). Only the hash is stored.
pub(crate) fn hash(secret: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
