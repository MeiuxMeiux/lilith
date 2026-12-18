//! Opt-outs keyed by the number's keyed index (W5-11c, `sms_optouts_sealed`): insert-only
//! revisions (triggers refuse UPDATE and DELETE); the newest row per index decides. No
//! row = opted in. Numbers are stored sealed only; every call runs [`seal::sync`] first.

use lilith_store::Conn;

use crate::error::{Result, SmsError};
use crate::seal::{self, Sealer};
use crate::web_host::mask;

/// `+` then 8..=15 digits, first digit 1-9.
pub fn e164(number: &str) -> Result<&str> {
    let digits = number.strip_prefix('+').unwrap_or("");
    let ok = (8..=15).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0');
    if ok {
        Ok(number)
    } else {
        Err(SmsError::Invalid("number is not E.164".into()))
    }
}

/// Who recorded the revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Keyword,
    Admin,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Keyword => "keyword",
            Source::Admin => "admin",
        }
    }
}

/// Append a revision: `out = true` opts the number out, `false` back in.
pub fn record(
    t: &Conn<'_>,
    s: &dyn Sealer,
    number: &str,
    (out, src, word): (bool, Source, &str),
    now: i64,
) -> Result<()> {
    let n = e164(number)?;
    seal::sync(t, s, now)?;
    let (idx, ct) = seal::seal(s, n)?;
    let action = if out { "out" } else { "in" };
    t.execute(
        "INSERT INTO sms_optouts_sealed (number_idx, number_sealed, action, source, word, set_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (&idx, &ct, action, src.as_str(), word, now),
    )?;
    Ok(())
}

/// True when the newest revision for `number` is `out`.
pub fn opted_out(t: &Conn<'_>, s: &dyn Sealer, number: &str, now: i64) -> Result<bool> {
    seal::sync(t, s, now)?;
    let idx = seal::idx(s, number)?;
    let row: Option<(String,)> = t.opt(
        "SELECT action FROM sms_optouts_sealed WHERE number_idx = ?1 ORDER BY seq DESC LIMIT 1",
        [&idx],
    )?;
    Ok(row.is_some_and(|r| r.0 == "out"))
}

/// One number's newest revision as admins see it: the number masked to its last four.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub masked: String,
    pub action: String,
    pub source: String,
    pub set_ms: i64,
}

/// Newest revision per number, newest first: `limit` rows from `offset`. Each number is
/// opened in memory to mask it; a wrong key is an error, never plaintext.
pub fn list(
    t: &Conn<'_>,
    s: &dyn Sealer,
    (limit, offset): (i64, i64),
    now: i64,
) -> Result<Vec<Listed>> {
    seal::sync(t, s, now)?;
    let q = "SELECT number_sealed, action, source, set_ms FROM sms_optouts_sealed o
             WHERE seq = (SELECT MAX(seq) FROM sms_optouts_sealed WHERE number_idx = o.number_idx)
             ORDER BY seq DESC LIMIT ?1 OFFSET ?2";
    let rows = t.all::<(Vec<u8>, String, String, i64)>(q, (limit, offset))?;
    rows.into_iter()
        .map(|(ct, action, source, set_ms)| {
            let masked = mask(&seal::open(s, &ct)?);
            Ok(Listed {
                masked,
                action,
                source,
                set_ms,
            })
        })
        .collect()
}
