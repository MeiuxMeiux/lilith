//! Numbers at rest (W5-11c): only [`Sealer`] ciphertext plus a keyed index is written.
//! `idx` = hex MAC (domain [`DOMAIN`]) of the E.164 string, used for equality lookups;
//! the sealed copy is opened in memory only, for display (last four) and send.
//! [`sync`] runs first in every transaction that reads or writes numbers: it checks the
//! sealer's key against the stored check MAC (a wrong key is refused, never a silent miss)
//! and copies any legacy plaintext rows (0001) forward, so they keep their effect.

use lilith_store::Conn;

use crate::error::{Result, SmsError};

/// MAC domain of the number index (opt-outs and outbox).
pub const DOMAIN: &str = "sms.number";
/// MAC domain of the key check.
const CHECK_DOMAIN: &str = "sms.keycheck";
/// Sealing purpose declared in plugin.toml as `seal:numbers`.
pub const PURPOSE: &str = "numbers";

/// Seals numbers at rest and keys their index. Injected by the host (vault-backed in
/// lilithd: per plugin + purpose keys, never seen by the plugin).
pub trait Sealer: Send + Sync {
    /// Encrypt (fresh nonce each call).
    fn seal(&self, plain: &[u8]) -> std::result::Result<Vec<u8>, String>;
    /// Decrypt and authenticate; any mismatch is an error.
    fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
    /// Keyed 32-byte MAC, stable for this key; `domain` separates uses.
    fn mac(&self, domain: &str, data: &[u8]) -> std::result::Result<[u8; 32], String>;
}

fn seal_err(e: String) -> SmsError {
    SmsError::Seal(e)
}

/// Keyed index (64 hex chars) of `number`.
pub fn idx(s: &dyn Sealer, number: &str) -> Result<String> {
    Ok(hex::encode(
        s.mac(DOMAIN, number.as_bytes()).map_err(seal_err)?,
    ))
}

/// (index, ciphertext) of `number`.
pub fn seal(s: &dyn Sealer, number: &str) -> Result<(String, Vec<u8>)> {
    let ct = s.seal(number.as_bytes()).map_err(seal_err)?;
    Ok((idx(s, number)?, ct))
}

/// Open a sealed number; a wrong key or tampered blob is an error, never plaintext.
pub fn open(s: &dyn Sealer, ct: &[u8]) -> Result<String> {
    let pt = s.open(ct).map_err(seal_err)?;
    String::from_utf8(pt).map_err(|_| seal_err("sealed number is not utf-8".into()))
}

/// One write transaction whose body returns plugin errors: any error rolls back and is
/// returned as itself (a sealer failure stays [`SmsError::Seal`]).
pub(crate) fn write<T>(
    store: &lilith_store::PluginStore,
    f: impl FnOnce(&Conn<'_>) -> Result<T>,
) -> Result<T> {
    let mut kept = None;
    let r = store.write(|t| {
        f(t).map_err(|e| {
            let msg = e.to_string();
            kept = Some(e);
            lilith_store::Error::Refused(msg)
        })
    });
    match (r, kept) {
        (_, Some(e)) => Err(e),
        (r, None) => Ok(r?),
    }
}

/// Key check, then copy legacy plaintext rows forward. Call first in the transaction.
pub(crate) fn sync(t: &Conn<'_>, s: &dyn Sealer, now: i64) -> Result<()> {
    check_key(t, s, now)?;
    copy_optouts(t, s)?;
    copy_outbox(t, s)
}

fn check_key(t: &Conn<'_>, s: &dyn Sealer, now: i64) -> Result<()> {
    let mac = hex::encode(s.mac(CHECK_DOMAIN, b"sms").map_err(seal_err)?);
    let q = "SELECT mac FROM sms_seal_check ORDER BY seq LIMIT 1";
    match t.opt::<(String,)>(q, [])? {
        Some((m,)) if m == mac => Ok(()),
        Some(_) => Err(seal_err(
            "sealer key does not match the stored numbers".into(),
        )),
        None => {
            let q = "INSERT INTO sms_seal_check (mac, set_ms) VALUES (?1, ?2)";
            t.execute(q, (&mac, now))?;
            Ok(())
        }
    }
}

/// Legacy opt-outs newer than the last copied one, oldest first, so copies keep their
/// order and land before any new sealed revision.
fn copy_optouts(t: &Conn<'_>, s: &dyn Sealer) -> Result<()> {
    let q = "SELECT json_array(seq, number, action, source, word, set_ms) FROM sms_optouts
             WHERE seq > (SELECT COALESCE(MAX(copied_from), 0) FROM sms_optouts_sealed)
             ORDER BY seq";
    for (row,) in t.all::<(String,)>(q, [])? {
        let v: serde_json::Value =
            serde_json::from_str(&row).map_err(|e| SmsError::Invalid(e.to_string()))?;
        let text = |i: usize| v[i].as_str().unwrap_or_default().to_owned();
        let (idx, ct) = seal(s, &text(1))?;
        t.execute(
            "INSERT INTO sms_optouts_sealed
               (number_idx, number_sealed, action, source, word, set_ms, copied_from)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                &idx,
                &ct,
                text(2),
                text(3),
                text(4),
                v[5].as_i64(),
                v[0].as_i64(),
            ),
        )?;
    }
    Ok(())
}

/// Legacy outbox rows (plaintext `to_number`) without a sealed side row.
fn copy_outbox(t: &Conn<'_>, s: &dyn Sealer) -> Result<()> {
    let q = "SELECT o.id, o.to_number FROM sms_outbox o INDEXED BY sms_outbox_legacy
             WHERE o.to_number <> ''
               AND NOT EXISTS (SELECT 1 FROM sms_outbox_to x WHERE x.outbox_id = o.id)";
    for (id, number) in t.all::<(i64, String)>(q, [])? {
        insert_to(t, s, id, &number)?;
    }
    Ok(())
}

/// The sealed side row for outbox row `id` (idempotent).
pub(crate) fn insert_to(t: &Conn<'_>, s: &dyn Sealer, id: i64, number: &str) -> Result<()> {
    let (idx, ct) = seal(s, number)?;
    t.execute(
        "INSERT INTO sms_outbox_to (outbox_id, to_idx, to_sealed) VALUES (?1, ?2, ?3)
         ON CONFLICT (outbox_id) DO NOTHING",
        (id, &idx, &ct),
    )?;
    Ok(())
}
