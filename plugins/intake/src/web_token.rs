//! Quote links: 128 random bits as 32 lowercase hex characters, shown once (in the admin
//! quote response). Only SHA-256(token) is stored, one row per quote revision, so a
//! database read never yields a working link and tokens cannot be enumerated.

use std::fmt::Write as _;

use lilith_store::{Conn, Store, Ulid};
use sha2::{Digest, Sha256};

/// Characters in a token (16 random bytes, hex).
pub const TOKEN_LEN: usize = 32;

fn hex(b: &[u8]) -> String {
    b.iter()
        .fold(String::with_capacity(b.len() * 2), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

/// A fresh token and its stored hash; `None` if the OS has no randomness to give.
pub(crate) fn fresh() -> Option<(String, String)> {
    let mut raw = [0u8; TOKEN_LEN / 2];
    getrandom::fill(&mut raw).ok()?;
    let tok = hex(&raw);
    let h = hash(&tok);
    Some((tok, h))
}

/// The stored form of a token.
pub(crate) fn hash(tok: &str) -> String {
    hex(&Sha256::digest(tok.as_bytes()))
}

/// Exactly 32 lowercase hex characters (anything else is a 404 without a lookup).
pub(crate) fn well_formed(tok: &str) -> bool {
    tok.len() == TOKEN_LEN && tok.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Store the link for quote `qid` of inquiry `iid`, in the caller's transaction.
pub(crate) fn insert(
    t: &Conn<'_>,
    hash: &str,
    qid: Ulid,
    iid: Ulid,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO intake_quote_tokens (hash, quote_id, inquiry_id, created_ms)
         VALUES (?1, ?2, ?3, ?4)",
        (hash, qid, iid, now),
    )
    .map(|_| ())
}

/// `(quote id, inquiry id)` for a token, if it names one.
pub(crate) fn find(store: &Store, tok: &str) -> lilith_store::Result<Option<(Ulid, Ulid)>> {
    if !well_formed(tok) {
        return Ok(None);
    }
    let h = hash(tok);
    store.read(|t| {
        t.opt(
            "SELECT quote_id, inquiry_id FROM intake_quote_tokens WHERE hash = ?1",
            [&h],
        )
    })
}
