//! Weekly salts and install hashes. `install_hash = HMAC-SHA256(week salt, install id)`,
//! truncated to 128 bits, hex. A salt row is blanked by UPDATE once 8 days old, so a
//! blanked week's hashes can never be linked to an install id again. Nothing deletes.

use hmac::{Hmac, KeyInit, Mac};
use lilith_store::Conn;
use sha2::Sha256;

/// Days a salt lives before it is blanked.
pub const SALT_DAYS: i64 = 8;

/// The week a day belongs to.
pub fn week(day: i64) -> i64 {
    day.div_euclid(7)
}

/// The install hash under one salt.
pub fn hash(salt: &[u8], install_id: &str) -> String {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(salt).expect("hmac takes any key length");
    m.update(install_id.as_bytes());
    m.finalize().into_bytes()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Blank every salt at least [`SALT_DAYS`] old. Returns the rows blanked.
pub fn blank_old(c: &Conn<'_>, today: i64) -> lilith_store::Result<usize> {
    c.execute(
        "UPDATE telemetry_salts SET salt = NULL WHERE salt IS NOT NULL AND created_day <= ?1",
        [today - SALT_DAYS],
    )
}

/// The salt for `today`'s week, created on first use. `None` only if the week's salt
/// was already blanked (cannot happen for the current week: it is < 8 days old).
pub fn current(c: &Conn<'_>, today: i64) -> lilith_store::Result<Option<Vec<u8>>> {
    let w = week(today);
    if let Some((salt,)) =
        c.opt::<(Option<Vec<u8>>,)>("SELECT salt FROM telemetry_salts WHERE week = ?1", [w])?
    {
        return Ok(salt);
    }
    let mut salt = vec![0u8; 32];
    getrandom::fill(&mut salt).map_err(|e| lilith_store::Error::Refused(format!("rng: {e}")))?;
    c.execute(
        "INSERT INTO telemetry_salts (week, salt, created_day) VALUES (?1, ?2, ?3)",
        (w, &salt[..], today),
    )?;
    Ok(Some(salt))
}

/// Every salt not yet blanked (for forget: an install's rows under any live salt).
pub fn live(c: &Conn<'_>) -> lilith_store::Result<Vec<Vec<u8>>> {
    Ok(c.all::<(Vec<u8>,)>(
        "SELECT salt FROM telemetry_salts WHERE salt IS NOT NULL",
        [],
    )?
    .into_iter()
    .map(|(s,)| s)
    .collect())
}
