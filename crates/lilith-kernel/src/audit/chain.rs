//! Canonical row encoding, the hash, and the chain walk.

use lilith_store::{FromRow, Store};
use sha2::{Digest, Sha256};

use super::Row;

/// `prev_hash` of the first row: 32 zero bytes, hex.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Rows read per page while verifying (bounded memory for long logs).
const PAGE: i64 = 2048;

/// `sha256(prev_hash || canonical row)`, lowercase hex. The canonical row is
/// `seq` and `ts` as 8-byte big-endian, then actor, action, target and data, each as an
/// 8-byte big-endian length followed by its UTF-8 bytes (unambiguous, no escaping).
pub fn row_hash(r: &Row) -> String {
    let mut h = Sha256::new();
    h.update(r.prev_hash.as_bytes());
    h.update(r.seq.to_be_bytes());
    h.update(r.ts.to_be_bytes());
    for f in [&r.actor, &r.action, &r.target, &r.data] {
        h.update((f.len() as u64).to_be_bytes());
        h.update(f.as_bytes());
    }
    format!("{:x}", h.finalize())
}

/// The result of [`verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every row chains; `head` is the last hash ([`GENESIS`] for an empty log).
    Intact { rows: i64, head: String },
    /// The first row that fails, and why. A missing row reports the `seq` expected there.
    Broken { seq: i64, reason: String },
}

impl FromRow for Row {
    fn from_row(r: &lilith_store::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Row {
            seq: r.get(0)?,
            ts: r.get(1)?,
            actor: r.get(2)?,
            action: r.get(3)?,
            target: r.get(4)?,
            data: r.get(5)?,
            prev_hash: r.get(6)?,
            hash: r.get(7)?,
        })
    }
}

/// Walk the whole chain in `seq` order: contiguous `seq` from 1, each `prev_hash` equal
/// to the previous row's `hash`, each `hash` equal to the recomputed one.
pub fn verify(store: &Store) -> lilith_store::Result<Verdict> {
    let (mut expect, mut prev) = (1_i64, GENESIS.to_string());
    loop {
        let rows: Vec<Row> = store.read(|c| {
            c.all(
                "SELECT seq, ts, actor, action, target, data, prev_hash, hash
                 FROM audit_log WHERE seq >= ?1 ORDER BY seq LIMIT ?2",
                [expect, PAGE],
            )
        })?;
        let n = rows.len() as i64;
        for r in rows {
            let bad = |reason: &str| Verdict::Broken {
                seq: expect,
                reason: reason.into(),
            };
            if r.seq != expect {
                return Ok(bad("row missing"));
            }
            if r.prev_hash != prev {
                return Ok(bad("prev_hash does not match the previous row"));
            }
            if row_hash(&r) != r.hash {
                return Ok(bad("hash does not match the row"));
            }
            prev = r.hash;
            expect += 1;
        }
        if n < PAGE {
            return Ok(Verdict::Intact {
                rows: expect - 1,
                head: prev,
            });
        }
    }
}
